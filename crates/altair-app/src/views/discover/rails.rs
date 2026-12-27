use crate::app::AltairApp;
use crate::components::{CardAction, badge_pill, render_app_card_with_selection, section_header};
use crate::state::{AltairState, Screen};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_favorites_shelf(
    state: &AltairState,
    view: Entity<AltairApp>,
    content_width: f32,
    cx: &App,
) -> Div {
    let fav_count = state.favorite_count();
    let collapsed = state.discover_favorites_collapsed;
    let v_tog = view.clone();
    let v_all = view.clone();
    let fav_items: Vec<altair_core::FavoriteAppEntry> = state
        .settings
        .favorite_apps
        .iter()
        .take(6)
        .cloned()
        .collect();

    v_flex()
        .gap_3()
        .p_4()
        .rounded(px(14.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().warning.opacity(0.32))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(cx.theme().warning)
                                .child("★"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(state.tf(
                                    "discover-favorites-title",
                                    &[("count", altair_core::FluentValue::from(fav_count as i64))],
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            Button::new("disc-fav-view-all")
                                .ghost()
                                .xsmall()
                                .label(state.t("discover-favorites-view-all"))
                                .on_click(move |_, _, cx| {
                                    v_all.update(cx, |app, cx| {
                                        app.state.browse_favorites_only = true;
                                        app.state.refresh_browse_results();
                                        app.navigate(Screen::Browse, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("disc-fav-collapse")
                                .ghost()
                                .xsmall()
                                .icon(if collapsed {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronUp
                                })
                                .on_click(move |_, _, cx| {
                                    v_tog.update(cx, |app, cx| {
                                        app.state.discover_favorites_collapsed =
                                            !app.state.discover_favorites_collapsed;
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
        )
        .when(!collapsed, |shelf| {
            shelf.child(
                div()
                    .grid()
                    .grid_cols(super::compute_discover_grid_cols(content_width, 3))
                    .gap_2p5()
                    .children(fav_items.into_iter().map(|fav| {
                        let is_inst = state.is_favorite_installed(&fav);
                        let v_act_inst = view.clone();
                        let v_act_open = view.clone();
                        let fav_name = fav.display_name.clone();
                        let fav_slug_inst = fav.catalog_slug.clone();
                        let fav_slug_open = fav.catalog_slug.clone();
                        let fav_src = fav.preferred_source;
                        let fav_pkg = fav.package_id.clone();
                        let has_src = fav_src.is_some()
                            && fav_src != Some(altair_core::PackageSourceKind::Unknown)
                            && fav_pkg.is_some();
                        div()
                            .p_2p5()
                            .rounded(px(10.0))
                            .bg(cx.theme().secondary.opacity(0.75))
                            .border_1()
                            .border_color(cx.theme().border)
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .truncate()
                                                    .child(fav.display_name.clone()),
                                            )
                                            .child(badge_pill(
                                                &if is_inst {
                                                    state.t("common-installed")
                                                } else {
                                                    state.t("common-not-installed")
                                                },
                                                if is_inst {
                                                    cx.theme().success
                                                } else {
                                                    cx.theme().muted_foreground
                                                },
                                                if is_inst {
                                                    cx.theme().success.opacity(0.14)
                                                } else {
                                                    cx.theme().popover
                                                },
                                            )),
                                    )
                                    .when(!is_inst && has_src, |row| {
                                        row.child(
                                            Button::new(SharedString::from(format!(
                                                "disc-fav-inst-{}",
                                                fav.canonical_key
                                            )))
                                            .primary()
                                            .xsmall()
                                            .label(state.t("action-install"))
                                            .on_click(move |_, window, cx| {
                                                if let (Some(src), Some(pkg)) =
                                                    (fav_src, fav_pkg.clone())
                                                {
                                                    let slug = fav_slug_inst.clone();
                                                    let nm = fav_name.clone();
                                                    v_act_inst.update(cx, |app, cx| {
                                                        app.enqueue_package_op(
                                                            slug,
                                                            pkg,
                                                            nm,
                                                            src,
                                                            altair_core::QueueTaskKind::Install,
                                                            false,
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                }
                                            }),
                                        )
                                    })
                                    .when(is_inst && fav_slug_open.is_some(), |row| {
                                        let slug_open = fav_slug_open.clone().unwrap_or_default();
                                        row.child(
                                            Button::new(SharedString::from(format!(
                                                "disc-fav-open-{}",
                                                fav.canonical_key
                                            )))
                                            .outline()
                                            .xsmall()
                                            .label(state.t("common-details"))
                                            .on_click(move |_, _, cx| {
                                                let s = slug_open.clone();
                                                v_act_open.update(cx, |app, cx| {
                                                    app.open_app_detail(&s, cx);
                                                });
                                            }),
                                        )
                                    }),
                            )
                    })),
            )
        })
}

pub(super) fn render_daily_featured_rail(
    app_indices: &[usize],
    state: &AltairState,
    view: Entity<AltairApp>,
    compact: bool,
    content_width: f32,
    cx: &App,
) -> Div {
    let title = state.t("discover-featured-today-title");
    let subtitle = state.t("discover-featured-today-subtitle");
    let badge_text = state.t("discover-featured-today-badge");
    v_flex()
        .gap_3()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(section_header(&title, Some(&subtitle), cx))
                .child(badge_pill(
                    &badge_text,
                    cx.theme().primary,
                    cx.theme().primary.opacity(0.14),
                )),
        )
        .child(render_card_grid(
            "disc-daily-feat",
            super::compute_discover_grid_cols(content_width, 4),
            app_indices,
            state,
            view,
            compact,
            cx,
        ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_rail(
    prefix: &str,
    title: &str,
    subtitle: Option<&str>,
    app_indices: &[usize],
    state: &AltairState,
    view: Entity<AltairApp>,
    compact: bool,
    content_width: f32,
    cx: &App,
) -> Div {
    v_flex()
        .gap_3()
        .child(section_header(title, subtitle, cx))
        .child(render_card_grid(
            prefix,
            super::compute_discover_grid_cols(content_width, 3),
            app_indices,
            state,
            view,
            compact,
            cx,
        ))
}

fn render_card_grid(
    prefix: &str,
    cols: u16,
    app_indices: &[usize],
    state: &AltairState,
    view: Entity<AltairApp>,
    compact: bool,
    cx: &App,
) -> Div {
    div()
        .grid()
        .grid_cols(cols)
        .gap_3()
        .children(app_indices.iter().filter_map(|&curated_idx| {
            let app = state.curated_apps.get(curated_idx)?;
            let installed = state.discover_installed_for_curated(curated_idx);
            let active_task = state.active_task_for_app(app);
            let is_selected = state.selected_catalog_slugs.contains(&app.slug);
            let is_fav = state.is_catalog_app_favorited(app);
            let app_fav = app.clone();
            let share_name = app.name.clone();
            let share_tip = state.t("share-tooltip-smart");
            let slug_sel = app.slug.clone();
            let slug_open = app.slug.clone();
            let slug_act = app.slug.clone();
            let v_sel = view.clone();
            let v_fav = view.clone();
            let v_share = view.clone();
            let v_open = view.clone();
            let v_act = view.clone();
            Some(render_app_card_with_selection(
                prefix,
                app,
                state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                installed,
                active_task,
                compact,
                is_selected,
                is_fav,
                &share_tip,
                move |_, cx| {
                    let s = slug_sel.clone();
                    v_sel.update(cx, |this, cx| {
                        if !this.state.selected_catalog_slugs.remove(&s) {
                            this.state.selected_catalog_slugs.insert(s);
                        }
                        cx.notify();
                    });
                },
                move |_, cx| {
                    let a = app_fav.clone();
                    v_fav.update(cx, |this, cx| {
                        this.toggle_favorite_catalog(&a, cx);
                    });
                },
                move |_url, _, cx| {
                    let nm = share_name.clone();
                    v_share.update(cx, |this, cx| {
                        let msg = this.state.tf(
                            "share-copied-toast",
                            &[("app", altair_core::FluentValue::from(nm))],
                        );
                        this.push_toast(None, msg, Some(crate::toasts::ToastLevel::Success), cx);
                    });
                },
                cx,
                move |_, cx| {
                    let s = slug_open.clone();
                    v_open.update(cx, |this, cx| {
                        this.open_app_detail(&s, cx);
                    });
                },
                move |action, window, cx| {
                    let s = slug_act.clone();
                    v_act.update(cx, |this, cx| match action {
                        CardAction::OpenDetail => this.open_app_detail(&s, cx),
                        CardAction::Install => {
                            this.enqueue_install_by_slug(&s, false, false, window, cx)
                        }
                        CardAction::Update => this.enqueue_upgrade_by_slug(&s, window, cx),
                    });
                },
            ))
        }))
}
