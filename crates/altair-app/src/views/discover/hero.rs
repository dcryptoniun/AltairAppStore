use crate::app::AltairApp;
use crate::components::{app_squircle_icon_with_cache, badge_pill};
use crate::state::{AltairState, Screen};
use altair_core::{CatalogApp, StarterPack};
use gpui_kit::assets::IconName;
use gpui_kit::component::animation::ease_out_cubic;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// Renders a silky-smooth 60 FPS vector circular pie countdown timer driven by GPUI's
/// native `with_animation` frame scheduler (zero background polling overhead).
fn circular_progress_pie(
    anim_id: SharedString,
    active: bool,
    fill_color: Hsla,
    track_color: Hsla,
    size_px: f32,
) -> AnyElement {
    let progress = Rc::new(Cell::new(0.0f32));
    let p_paint = Rc::clone(&progress);
    let inner = div().w(px(size_px)).h(px(size_px)).flex_shrink_0().child(
        canvas(
            move |_bounds, _window, _cx| p_paint.get(),
            move |bounds, delta, window, _cx| {
                let cx = bounds.origin.x + bounds.size.width * 0.5;
                let cy = bounds.origin.y + bounds.size.height * 0.5;
                let radius = bounds.size.width.min(bounds.size.height) * 0.5;
                let steps = 36usize;

                let mut track = PathBuilder::fill();
                for i in 0..=steps {
                    let a = -std::f32::consts::FRAC_PI_2
                        + (i as f32 / steps as f32) * std::f32::consts::TAU;
                    let p = point(cx + radius * a.cos(), cy + radius * a.sin());
                    if i == 0 {
                        track.move_to(p);
                    } else {
                        track.line_to(p);
                    }
                }
                track.close();
                if let Ok(path) = track.build() {
                    window.paint_path(path, track_color);
                }

                let clamped = delta.clamp(0.0, 1.0);
                if clamped > 0.005 {
                    let segs = ((steps as f32) * clamped).ceil().max(2.0) as usize;
                    let mut wedge = PathBuilder::fill();
                    wedge.move_to(point(cx, cy));
                    for i in 0..=segs {
                        let t = (i as f32 / segs as f32) * clamped;
                        let a = -std::f32::consts::FRAC_PI_2 + t * std::f32::consts::TAU;
                        wedge.line_to(point(cx + radius * a.cos(), cy + radius * a.sin()));
                    }
                    wedge.close();
                    if let Ok(path) = wedge.build() {
                        window.paint_path(path, fill_color);
                    }
                }
            },
        )
        .size_full(),
    );

    if active {
        inner
            .with_animation(
                anim_id,
                Animation::new(Duration::from_secs(8)),
                move |el, delta| {
                    progress.set(delta);
                    el
                },
            )
            .into_any_element()
    } else {
        inner.into_any_element()
    }
}

/// Renders an MS Store-style bento hero: large auto-rotating pack carousel with smooth slide
/// transition + 60fps circular pie timer + dots on the left, and Favorite Apps + 2 rotating
/// distinct spotlight tiles on the right.
pub(super) fn render_hero_banner(
    state: &AltairState,
    pack: &StarterPack,
    active_idx: usize,
    hero_promo: &[usize],
    content_width: f32,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let total_packs = state.starter_packs.len();
    let show_side_bento = content_width >= 960.0;

    let primary_card =
        render_primary_carousel_card(state, pack, active_idx, total_packs, view.clone(), cx);

    if !show_side_bento {
        return v_flex()
            .w_full()
            .gap_2()
            .child(primary_card)
            .when(total_packs > 1, |col| {
                col.child(render_carousel_dots(
                    active_idx,
                    total_packs,
                    view.clone(),
                    cx,
                ))
            });
    }

    // Two distinct high-popularity / FOSS / portable spotlight apps rotated daily and on refresh,
    // excluded from Featured Today and the collection rails below.
    let promo_apps: Vec<&CatalogApp> = hero_promo
        .iter()
        .filter_map(|&ix| state.curated_apps.get(ix))
        .take(2)
        .collect();

    let side_col =
        v_flex()
            .w(px(360.0))
            .flex_shrink_0()
            .gap_3()
            .child(render_side_favorites_card(state, view.clone(), cx))
            .when(!promo_apps.is_empty(), |col| {
                let accent_pairs = [
                    (rgb(0x1D_4E_D8).into(), rgb(0x0E_A5_E9).into()),
                    (rgb(0x7C_3A_ED).into(), rgb(0xEC_48_99).into()),
                ];
                col.child(h_flex().w_full().gap_3().children(
                    promo_apps.into_iter().enumerate().map(|(i, app)| {
                        let (c1, c2) = accent_pairs[i % accent_pairs.len()];
                        render_compact_promo_tile(state, app, c1, c2, view.clone(), cx)
                    }),
                ))
            });

    h_flex()
        .w_full()
        .items_start()
        .gap_3()
        .child(
            v_flex()
                .flex_1()
                .min_w(px(0.0))
                .gap_2()
                .child(primary_card)
                .when(total_packs > 1, |col| {
                    col.child(render_carousel_dots(active_idx, total_packs, view, cx))
                }),
        )
        .child(side_col)
}

fn render_carousel_dots(
    active_idx: usize,
    total_packs: usize,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let dot_count = total_packs.min(8);
    h_flex()
        .w_full()
        .justify_center()
        .items_center()
        .gap_1p5()
        .pt_0p5()
        .children((0..dot_count).map(|idx| {
            let is_active = idx == (active_idx % total_packs);
            let v_dot = view.clone();
            div()
                .id(SharedString::from(format!("hero-dot-{idx}")))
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
                        let prev = app.state.spotlight_index;
                        app.state.spotlight_slide_dir = if idx >= prev { 1 } else { -1 };
                        app.state.spotlight_index = idx;
                        app.state.spotlight_anim_gen = app.state.spotlight_anim_gen.wrapping_add(1);
                        app.state.spotlight_manual_interaction_at = Some(std::time::Instant::now());
                        cx.notify();
                    });
                })
        }))
}

fn render_primary_carousel_card(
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
    let pack_slug = pack.slug.clone();
    let app_slugs = pack.app_slugs.clone();
    let paused = state.spotlight_paused;
    let reduced = state.effective_reduced_motion();
    let anim_gen = state.spotlight_anim_gen;
    let slide_offset = if state.spotlight_slide_dir >= 0 {
        28.0f32
    } else {
        -28.0f32
    };

    let slide_tints: [(Hsla, Hsla); 4] = [
        (
            cx.theme().primary.opacity(0.28),
            cx.theme().accent.opacity(0.10),
        ),
        (hsla(0.57, 0.72, 0.36, 0.30), hsla(0.74, 0.65, 0.42, 0.10)),
        (hsla(0.43, 0.65, 0.30, 0.28), hsla(0.54, 0.70, 0.38, 0.10)),
        (hsla(0.08, 0.72, 0.36, 0.26), hsla(0.92, 0.62, 0.40, 0.10)),
    ];
    let (tint_a, tint_b) = slide_tints[active_idx % slide_tints.len()];

    let primary = cx.theme().primary;
    let border = primary.opacity(0.32);
    let pie_active =
        !paused && !reduced && total_packs > 1 && state.active_pack_preview_slug.is_none();

    let body_content = v_flex()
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
                .max_w(px(560.0))
                .child(state.localized_pack_description(pack)),
        )
        .child(
            h_flex()
                .gap_2()
                .pt_2()
                .children(pack.app_slugs.iter().take(6).filter_map(|slug| {
                    state.curated_app_by_slug(slug).map(|a| {
                        app_squircle_icon_with_cache(
                            a,
                            state.icon_paths.get(&a.slug).map(|p| p.as_path()),
                            34.0,
                        )
                    })
                })),
        );

    let animated_body: AnyElement = if reduced {
        body_content.into_any_element()
    } else {
        body_content
            .with_animation(
                SharedString::from(format!("hero-slide-{active_idx}-{anim_gen}")),
                Animation::new(Duration::from_millis(320)).with_easing(ease_out_cubic),
                move |el, delta| {
                    el.ml(px((1.0 - delta) * slide_offset))
                        .opacity(0.2 + 0.8 * delta)
                },
            )
            .into_any_element()
    };

    div()
        .id("disc-hero-banner")
        .w_full()
        .min_h(px(290.0))
        .p_6()
        .rounded(px(16.0))
        .overflow_hidden()
        .bg(linear_gradient(
            135.0,
            linear_color_stop(tint_a, 0.0),
            linear_color_stop(tint_b, 1.0),
        ))
        .border_1()
        .border_color(border)
        .shadow_sm()
        .hover(move |s| s.border_color(primary.opacity(0.58)).shadow_md())
        .child(
            v_flex()
                .h_full()
                .min_h(px(242.0))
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
                            cx.theme().accent.opacity(0.18),
                        ))
                        .child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(
                                    Button::new("hero-prev")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ChevronLeft)
                                        .tooltip("Previous spotlight")
                                        .on_click(move |_, _, cx| {
                                            v_prev.update(cx, |app, cx| {
                                                let len = app.state.starter_packs.len().max(1);
                                                app.state.spotlight_slide_dir = -1;
                                                app.state.spotlight_index =
                                                    (app.state.spotlight_index + len - 1) % len;
                                                app.state.spotlight_anim_gen =
                                                    app.state.spotlight_anim_gen.wrapping_add(1);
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
                                        .tooltip("Next spotlight")
                                        .on_click(move |_, _, cx| {
                                            v_next.update(cx, |app, cx| {
                                                let len = app.state.starter_packs.len().max(1);
                                                app.state.spotlight_slide_dir = 1;
                                                app.state.spotlight_index =
                                                    (app.state.spotlight_index + 1) % len;
                                                app.state.spotlight_anim_gen =
                                                    app.state.spotlight_anim_gen.wrapping_add(1);
                                                app.state.spotlight_manual_interaction_at =
                                                    Some(std::time::Instant::now());
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                )
                .child(animated_body)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        // Bottom-left silky-smooth 60 FPS circular pie timer + pause/play toggle
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .when(total_packs > 1, |row| {
                                    row.child(
                                        div()
                                            .id("hero-timer-toggle")
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .p_1()
                                            .rounded_full()
                                            .hover(|s| s.bg(cx.theme().foreground.opacity(0.12)))
                                            .tooltip(move |window, cx| {
                                                let lbl = if paused {
                                                    "Resume auto-rotation"
                                                } else {
                                                    "Pause auto-rotation"
                                                };
                                                Tooltip::new(lbl).build(window, cx)
                                            })
                                            .on_click(move |_, _, cx| {
                                                v_pause.update(cx, |app, cx| {
                                                    app.state.spotlight_paused =
                                                        !app.state.spotlight_paused;
                                                    app.state.spotlight_anim_gen = app
                                                        .state
                                                        .spotlight_anim_gen
                                                        .wrapping_add(1);
                                                    cx.notify();
                                                });
                                            })
                                            .child(if paused {
                                                Icon::new(IconName::Play)
                                                    .small()
                                                    .text_color(cx.theme().foreground)
                                                    .into_any_element()
                                            } else {
                                                circular_progress_pie(
                                                    SharedString::from(format!(
                                                        "hero-pie-{active_idx}-{anim_gen}"
                                                    )),
                                                    pie_active,
                                                    cx.theme().foreground.opacity(0.90),
                                                    cx.theme().foreground.opacity(0.24),
                                                    14.0,
                                                )
                                            }),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("hero-explore")
                                        .outline()
                                        .label(state.t("discover-explore-pack"))
                                        .tooltip("View and pick individual apps inside this pack")
                                        .on_click(move |_, _, cx| {
                                            let slug = pack_slug.clone();
                                            v_open.update(cx, |app, cx| {
                                                let preselected = app
                                                    .state
                                                    .starter_packs
                                                    .iter()
                                                    .find(|p| p.slug == slug)
                                                    .map(|p| {
                                                        p.app_slugs
                                                            .iter()
                                                            .filter(|s| {
                                                                app.state
                                                                    .curated_app_by_slug(s)
                                                                    .is_some_and(|a| {
                                                                        app.state
                                                                            .find_installed_for_app(
                                                                                a,
                                                                            )
                                                                            .is_none()
                                                                    })
                                                            })
                                                            .cloned()
                                                            .collect()
                                                    })
                                                    .unwrap_or_default();
                                                app.state.pack_preview_selected = preselected;
                                                app.state.active_pack_preview_slug = Some(slug);
                                                cx.notify();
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

fn render_side_favorites_card(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> Div {
    let fav_count = state.favorite_count();
    let fav_items: Vec<altair_core::FavoriteAppEntry> = state
        .settings
        .favorite_apps
        .iter()
        .take(4)
        .cloned()
        .collect();
    let v_all = view.clone();
    let v_browse = view.clone();
    let warn = cx.theme().warning;
    let primary = cx.theme().primary;

    v_flex()
        .w_full()
        .h(px(166.0))
        .p_4()
        .rounded(px(14.0))
        .justify_between()
        .gap_2p5()
        .bg(linear_gradient(
            135.0,
            linear_color_stop(warn.opacity(0.18), 0.0),
            linear_color_stop(primary.opacity(0.10), 1.0),
        ))
        .border_1()
        .border_color(warn.opacity(0.32))
        .hover(move |s| s.border_color(warn.opacity(0.55)).shadow_md())
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .min_w(px(0.0))
                        .child(div().text_sm().font_bold().text_color(warn).child("★"))
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .truncate()
                                .child("Favorite Apps"),
                        )
                        .when(fav_count > 0, |row| {
                            row.child(badge_pill(&fav_count.to_string(), warn, warn.opacity(0.18)))
                        }),
                )
                .child(
                    Button::new("disc-side-fav-all")
                        .ghost()
                        .xsmall()
                        .label("Show All")
                        .tooltip(state.t("discover-favorites-view-all"))
                        .on_click(move |_, _, cx| {
                            v_all.update(cx, |app, cx| {
                                app.state.browse_favorites_only = true;
                                app.state.refresh_browse_results();
                                app.navigate(Screen::Browse, cx);
                            });
                        }),
                ),
        )
        .child(if fav_items.is_empty() {
            v_flex()
                .flex_1()
                .justify_between()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Star apps to pin them here for quick access and reinstall."),
                )
                .child(
                    Button::new("disc-side-fav-browse")
                        .outline()
                        .xsmall()
                        .icon(IconName::LayoutGrid)
                        .label("Browse Apps")
                        .on_click(move |_, _, cx| {
                            v_browse.update(cx, |app, cx| {
                                app.state.browse_favorites_only = false;
                                app.state.refresh_browse_results();
                                app.navigate(Screen::Browse, cx);
                            });
                        }),
                )
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h(px(0.0))
                .grid()
                .grid_cols(2)
                .gap_2()
                .children(fav_items.into_iter().map(|fav| {
                    let is_inst = state.is_favorite_installed(&fav);
                    let catalog_app = fav
                        .catalog_slug
                        .as_deref()
                        .and_then(|s| state.curated_app_by_slug(s));
                    let slug_open = fav.catalog_slug.clone();
                    let v_open = view.clone();
                    let initial = fav
                        .display_name
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_else(|| "★".to_string());
                    let dot_color = if is_inst {
                        cx.theme().success
                    } else {
                        cx.theme().muted_foreground.opacity(0.45)
                    };
                    let icon_el: AnyElement = match catalog_app {
                        Some(app) => app_squircle_icon_with_cache(
                            app,
                            state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                            26.0,
                        )
                        .into_any_element(),
                        None => div()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(7.0))
                            .flex_shrink_0()
                            .bg(warn.opacity(0.20))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_bold()
                            .text_color(warn)
                            .child(initial)
                            .into_any_element(),
                    };

                    div()
                        .id(SharedString::from(format!(
                            "disc-side-fav-{}",
                            fav.canonical_key
                        )))
                        .w_full()
                        .h_full()
                        .px_2()
                        .py_1p5()
                        .rounded(px(9.0))
                        .cursor_pointer()
                        .bg(cx.theme().background.opacity(0.45))
                        .border_1()
                        .border_color(cx.theme().border.opacity(0.75))
                        .hover(move |s| s.border_color(warn.opacity(0.55)))
                        .on_click(move |_, _, cx| {
                            let s = slug_open.clone();
                            v_open.update(cx, |app, cx| {
                                if let Some(slug) = s {
                                    app.open_app_detail(&slug, cx);
                                } else {
                                    app.state.browse_favorites_only = true;
                                    app.state.refresh_browse_results();
                                    app.navigate(Screen::Browse, cx);
                                }
                            });
                        })
                        .child(
                            h_flex()
                                .h_full()
                                .items_center()
                                .gap_2()
                                .child(icon_el)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .text_xs()
                                        .font_medium()
                                        .text_color(cx.theme().foreground)
                                        .truncate()
                                        .child(fav.display_name.clone()),
                                )
                                .child(
                                    div()
                                        .w(px(6.0))
                                        .h(px(6.0))
                                        .rounded_full()
                                        .flex_shrink_0()
                                        .bg(dot_color),
                                ),
                        )
                }))
                .into_any_element()
        })
}

fn render_compact_promo_tile(
    state: &AltairState,
    app: &CatalogApp,
    c1: Hsla,
    c2: Hsla,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let slug = app.slug.clone();
    let id = format!("disc-promo-{}", app.slug);
    div()
        .id(SharedString::from(id))
        .flex_1()
        .min_w(px(0.0))
        .h(px(112.0))
        .p_3p5()
        .rounded(px(14.0))
        .cursor_pointer()
        .bg(linear_gradient(
            135.0,
            linear_color_stop(c1.opacity(0.36), 0.0),
            linear_color_stop(c2.opacity(0.20), 1.0),
        ))
        .border_1()
        .border_color(c2.opacity(0.30))
        .hover(move |s| s.border_color(c2.opacity(0.65)).shadow_md())
        .on_click(move |_, _, cx| {
            let s = slug.clone();
            view.update(cx, |a, cx| a.open_app_detail(&s, cx));
        })
        .child(
            v_flex()
                .h_full()
                .justify_between()
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_start()
                        .gap_1p5()
                        .child(app_squircle_icon_with_cache(
                            app,
                            state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                            34.0,
                        ))
                        .when_some(
                            app.has_badge(altair_core::BadgeKind::Foss)
                                .then_some("FOSS")
                                .or_else(|| {
                                    app.has_badge(altair_core::BadgeKind::Portable)
                                        .then_some("Portable")
                                }),
                            |row, label| {
                                row.child(badge_pill(
                                    label,
                                    cx.theme().foreground.opacity(0.92),
                                    c2.opacity(0.28),
                                ))
                            },
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .truncate()
                        .child(app.name.clone()),
                ),
        )
}

/// Interactive overlay modal letting users browse, check, and install individual apps inside a Starter Pack.
pub fn render_pack_preview_modal(
    state: &AltairState,
    pack: &StarterPack,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let v_bg = view.clone();
    let v_close = view.clone();
    let v_inst_sel = view.clone();
    let v_inst_all = view.clone();
    let v_all_packs = view.clone();

    let apps: Vec<&CatalogApp> = pack
        .app_slugs
        .iter()
        .filter_map(|s| state.curated_app_by_slug(s))
        .collect();
    let selected_slugs: Vec<String> = apps
        .iter()
        .filter(|a| state.pack_preview_selected.contains(&a.slug))
        .map(|a| a.slug.clone())
        .collect();
    let all_slugs: Vec<String> = apps.iter().map(|a| a.slug.clone()).collect();
    let sel_count = selected_slugs.len();

    div()
        .id("pack-preview-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00_00_00_88))
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .occlude()
        .on_click(move |_, _, cx| {
            v_bg.update(cx, |app, cx| {
                app.state.active_pack_preview_slug = None;
                cx.notify();
            });
        })
        .child(
            div()
                .id("pack-preview-card")
                .w_full()
                .max_w(px(640.0))
                .max_h(px(600.0))
                .rounded(px(16.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().primary.opacity(0.4))
                .shadow_lg()
                .p_5()
                .flex()
                .flex_col()
                .gap_4()
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    h_flex()
                        .justify_between()
                        .items_start()
                        .gap_3()
                        .child(
                            v_flex()
                                .gap_1()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(badge_pill(
                                    &state.t("discover-featured-pack-badge"),
                                    cx.theme().accent,
                                    cx.theme().accent.opacity(0.16),
                                ))
                                .child(
                                    div()
                                        .text_xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.localized_pack_name(pack)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.localized_pack_description(pack)),
                                ),
                        )
                        .child(
                            Button::new("pack-prev-close")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .tooltip("Close")
                                .on_click(move |_, _, cx| {
                                    v_close.update(cx, |app, cx| {
                                        app.state.active_pack_preview_slug = None;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .child(
                    div()
                        .id("pack-preview-list")
                        .flex_1()
                        .min_h(px(120.0))
                        .max_h(px(360.0))
                        .overflow_y_scrollbar()
                        .child(
                            v_flex()
                                .gap_2()
                                .pr_2()
                                .children(apps.into_iter().map(|app| {
                                    let is_inst = state.find_installed_for_app(app).is_some();
                                    let checked = state.pack_preview_selected.contains(&app.slug);
                                    let slug_chk = app.slug.clone();
                                    let slug_open = app.slug.clone();
                                    let slug_one = app.slug.clone();
                                    let v_chk = view.clone();
                                    let v_det = view.clone();
                                    let v_one = view.clone();
                                    let summary = if app.summary.trim().is_empty() {
                                        app.publisher.clone()
                                    } else {
                                        app.summary.clone()
                                    };
                                    h_flex()
                                        .w_full()
                                        .items_center()
                                        .gap_3()
                                        .p_2p5()
                                        .rounded(px(10.0))
                                        .bg(cx.theme().secondary.opacity(0.65))
                                        .border_1()
                                        .border_color(if checked {
                                            cx.theme().primary.opacity(0.45)
                                        } else {
                                            cx.theme().border
                                        })
                                        .child(
                                            Checkbox::new(SharedString::from(format!(
                                                "pack-chk-{}",
                                                app.slug
                                            )))
                                            .checked(checked)
                                            .on_click(move |_, _, cx| {
                                                let s = slug_chk.clone();
                                                v_chk.update(cx, |root, cx| {
                                                    if !root.state.pack_preview_selected.remove(&s)
                                                    {
                                                        root.state.pack_preview_selected.insert(s);
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                        )
                                        .child(app_squircle_icon_with_cache(
                                            app,
                                            state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                                            34.0,
                                        ))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "pack-open-{}",
                                                    app.slug
                                                )))
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .cursor_pointer()
                                                .on_click(move |_, _, cx| {
                                                    let s = slug_open.clone();
                                                    v_det.update(cx, |root, cx| {
                                                        root.state.active_pack_preview_slug = None;
                                                        root.open_app_detail(&s, cx);
                                                    });
                                                })
                                                .child(
                                                    v_flex()
                                                        .gap_0p5()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .truncate()
                                                                .child(app.name.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .truncate()
                                                                .child(summary),
                                                        ),
                                                ),
                                        )
                                        .child(if is_inst {
                                            badge_pill(
                                                &state.t("action-installed"),
                                                cx.theme().success,
                                                cx.theme().success.opacity(0.16),
                                            )
                                            .into_any_element()
                                        } else {
                                            Button::new(SharedString::from(format!(
                                                "pack-inst-{}",
                                                app.slug
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::Download)
                                            .label(state.t("action-install"))
                                            .on_click(move |_, window, cx| {
                                                let s = vec![slug_one.clone()];
                                                v_one.update(cx, |root, cx| {
                                                    root.install_pack(&s, window, cx);
                                                });
                                            })
                                            .into_any_element()
                                        })
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .pt_1()
                        .child(
                            Button::new("pack-prev-all-packs")
                                .ghost()
                                .small()
                                .icon(IconName::Package)
                                .label("All Starter Packs")
                                .on_click(move |_, _, cx| {
                                    v_all_packs.update(cx, |app, cx| {
                                        app.state.active_pack_preview_slug = None;
                                        app.navigate(Screen::Packs, cx);
                                    });
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .when(sel_count > 0, |row| {
                                    row.child(
                                        Button::new("pack-prev-inst-sel")
                                            .primary()
                                            .small()
                                            .icon(IconName::Download)
                                            .label(state.tf(
                                                "discover-install-selected",
                                                &[(
                                                    "count",
                                                    altair_core::FluentValue::from(
                                                        sel_count as i64,
                                                    ),
                                                )],
                                            ))
                                            .on_click(move |_, window, cx| {
                                                let slugs = selected_slugs.clone();
                                                v_inst_sel.update(cx, |app, cx| {
                                                    app.state.active_pack_preview_slug = None;
                                                    app.install_pack(&slugs, window, cx);
                                                });
                                            }),
                                    )
                                })
                                .child(
                                    Button::new("pack-prev-inst-all")
                                        .outline()
                                        .small()
                                        .label(state.tf(
                                            "discover-install-all",
                                            &[(
                                                "count",
                                                altair_core::FluentValue::from(
                                                    all_slugs.len() as i64
                                                ),
                                            )],
                                        ))
                                        .on_click(move |_, window, cx| {
                                            let slugs = all_slugs.clone();
                                            v_inst_all.update(cx, |app, cx| {
                                                app.state.active_pack_preview_slug = None;
                                                app.install_pack(&slugs, window, cx);
                                            });
                                        }),
                                ),
                        ),
                ),
        )
}
