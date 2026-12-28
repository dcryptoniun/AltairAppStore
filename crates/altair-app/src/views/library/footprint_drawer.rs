use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use altair_core::{FootprintBucket, InstalledApp, format_bytes};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::PathBuf;

/// Renders the expandable 3-bucket Storage Footprint Breakdown drawer for the selected Library app.
pub(super) fn render_footprint_drawer(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Option<Div> {
    let app_key = state.footprint_drawer_app_id.as_deref()?;
    let inst: &InstalledApp = state
        .installed
        .iter()
        .find(|a| a.effective_package_id().eq_ignore_ascii_case(app_key))?;
    let fp = state.footprint_cache.get(&app_key.to_ascii_lowercase());
    let cleaning = state.footprint_cleaning_app_id.as_deref() == Some(app_key);

    let install_color = cx.theme().primary;
    let data_color = Hsla::from(rgb(0x63_66_F1));
    let cache_color = Hsla::from(rgb(0xD9_77_06));

    let v_close = view.clone();
    let v_rescan = view.clone();
    let v_clean = view.clone();
    let v_uninst = view;

    let key_rescan = inst.effective_package_id().to_string();
    let key_clean = inst.effective_package_id().to_string();
    let inst_uninst = inst.clone();

    let total_bytes = fp.map(|f| f.total_bytes()).unwrap_or(0);
    let cache_bytes = fp.map(|f| f.cache_bytes).unwrap_or(0);
    let has_cache_paths = fp.is_some_and(|f| !f.cache_paths().is_empty());

    Some(
        div()
            .p_4()
            .rounded(px(12.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().primary.opacity(0.45))
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        // Header row
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .flex_wrap()
                                    .child(
                                        Icon::new(IconName::HardDrive)
                                            .small()
                                            .text_color(cx.theme().primary),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(format!(
                                                "{} — {}",
                                                inst.name,
                                                state.t("footprint-drawer-title")
                                            )),
                                    )
                                    .when_some(fp, |row, f| {
                                        row.child(badge_pill(
                                            &format_bytes(f.total_bytes()),
                                            cx.theme().primary,
                                            cx.theme().primary.opacity(0.14),
                                        ))
                                        .when(
                                            f.partial_access,
                                            |r| {
                                                r.child(badge_pill(
                                                    &state.t("footprint-partial-admin"),
                                                    cache_color,
                                                    cache_color.opacity(0.16),
                                                ))
                                            },
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .child(
                                        Button::new("fp-rescan-one")
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::RefreshCw)
                                            .label(state.t("footprint-rescan-one"))
                                            .on_click(move |_, _, cx| {
                                                let k = key_rescan.clone();
                                                v_rescan.update(cx, |app, cx| {
                                                    app.invalidate_and_rescan_footprint(&k, cx);
                                                });
                                            }),
                                    )
                                    .when(has_cache_paths && cache_bytes > 0, |row| {
                                        row.child(
                                            Button::new("fp-clean-cache")
                                                .primary()
                                                .xsmall()
                                                .disabled(cleaning)
                                                .icon(IconName::Trash)
                                                .label(if cleaning {
                                                    state.t("cleaner-cleaning")
                                                } else {
                                                    state.tf(
                                                        "footprint-clean-cache",
                                                        &[(
                                                            "size",
                                                            altair_core::FluentValue::from(
                                                                format_bytes(cache_bytes),
                                                            ),
                                                        )],
                                                    )
                                                })
                                                .on_click(move |_, _, cx| {
                                                    let k = key_clean.clone();
                                                    v_clean.update(cx, |app, cx| {
                                                        app.clean_app_cache_for_footprint(k, cx);
                                                    });
                                                }),
                                        )
                                    })
                                    .child(
                                        Button::new("fp-deep-uninstall")
                                            .danger()
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::TriangleAlert)
                                            .label(state.t("footprint-deep-uninstall"))
                                            .on_click(move |_, _, cx| {
                                                let target = inst_uninst.clone();
                                                v_uninst.update(cx, |app, cx| {
                                                    app.open_uninstall_confirm_modal(
                                                        vec![target],
                                                        false,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("fp-close")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .tooltip("Close Storage Breakdown (Esc)")
                                            .on_click(move |_, _, cx| {
                                                v_close.update(cx, |app, cx| {
                                                    app.close_footprint_drawer(cx);
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .child(if let Some(f) = fp {
                        let (inst_pct, data_pct, cache_pct) = f.bucket_fractions();
                        let bar_total_w = 100.0;
                        let inst_w = if total_bytes > 0 {
                            (inst_pct * bar_total_w).max(if f.install_bytes > 0 {
                                2.0
                            } else {
                                0.0
                            })
                        } else {
                            0.0
                        };
                        let data_w = if total_bytes > 0 {
                            (data_pct * bar_total_w).max(if f.data_bytes > 0 { 2.0 } else { 0.0 })
                        } else {
                            0.0
                        };
                        let cache_w = if total_bytes > 0 {
                            (cache_pct * bar_total_w).max(if f.cache_bytes > 0 { 2.0 } else { 0.0 })
                        } else {
                            0.0
                        };

                        v_flex()
                            .gap_2p5()
                            // 3-segment stacked bar
                            .child(
                                div()
                                    .w_full()
                                    .h(px(10.0))
                                    .rounded(px(999.0))
                                    .overflow_hidden()
                                    .bg(cx.theme().secondary)
                                    .child(
                                        h_flex()
                                            .size_full()
                                            .when(inst_w > 0.0, |b| {
                                                b.child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(inst_w / 100.0))
                                                        .bg(install_color),
                                                )
                                            })
                                            .when(data_w > 0.0, |b| {
                                                b.child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(data_w / 100.0))
                                                        .bg(data_color),
                                                )
                                            })
                                            .when(cache_w > 0.0, |b| {
                                                b.child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(cache_w / 100.0))
                                                        .bg(cache_color),
                                                )
                                            }),
                                    ),
                            )
                            // Legend row
                            .child(
                                h_flex()
                                    .gap_4()
                                    .flex_wrap()
                                    .child(bucket_legend_item(
                                        &state.t("footprint-bucket-install"),
                                        f.install_bytes,
                                        inst_pct,
                                        install_color,
                                        cx,
                                    ))
                                    .child(bucket_legend_item(
                                        &state.t("footprint-bucket-data"),
                                        f.data_bytes,
                                        data_pct,
                                        data_color,
                                        cx,
                                    ))
                                    .child(bucket_legend_item(
                                        &state.t("footprint-bucket-cache"),
                                        f.cache_bytes,
                                        cache_pct,
                                        cache_color,
                                        cx,
                                    )),
                            )
                            // Attributed paths list
                            .when(!f.paths.is_empty(), |col| {
                                col.child(v_flex().gap_1().children(
                                    f.paths.iter().enumerate().map(|(idx, p)| {
                                        let (dot_color, b_label) = match p.bucket {
                                            FootprintBucket::Install => {
                                                (install_color, state.t("footprint-bucket-install"))
                                            }
                                            FootprintBucket::UserData => {
                                                (data_color, state.t("footprint-bucket-data"))
                                            }
                                            FootprintBucket::Cache => {
                                                (cache_color, state.t("footprint-bucket-cache"))
                                            }
                                        };
                                        let conf_lbl = if p.confidence == "exact" {
                                            state.t("footprint-confidence-exact")
                                        } else {
                                            state.t("footprint-confidence-matched")
                                        };
                                        let open_p = PathBuf::from(&p.path);
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .gap_2()
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded(px(7.0))
                                            .bg(cx.theme().secondary.opacity(0.45))
                                            .child(
                                                h_flex()
                                                    .gap_2()
                                                    .items_center()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        div()
                                                            .w(px(8.0))
                                                            .h(px(8.0))
                                                            .rounded(px(999.0))
                                                            .flex_shrink_0()
                                                            .bg(dot_color),
                                                    )
                                                    .child(badge_pill(
                                                        &b_label,
                                                        dot_color,
                                                        dot_color.opacity(0.14),
                                                    ))
                                                    .child(badge_pill(
                                                        &conf_lbl,
                                                        cx.theme().muted_foreground,
                                                        cx.theme().popover,
                                                    ))
                                                    .when(p.access_denied, |r| {
                                                        r.child(badge_pill(
                                                            &state.t("footprint-access-denied"),
                                                            cache_color,
                                                            cache_color.opacity(0.14),
                                                        ))
                                                    })
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().foreground)
                                                            .truncate()
                                                            .child(p.path.clone()),
                                                    ),
                                            )
                                            .child(
                                                h_flex()
                                                    .gap_2()
                                                    .items_center()
                                                    .flex_shrink_0()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(cx.theme().foreground)
                                                            .child(format_bytes(p.bytes)),
                                                    )
                                                    .child(
                                                        Button::new(SharedString::from(format!(
                                                            "fp-open-{idx}"
                                                        )))
                                                        .ghost()
                                                        .xsmall()
                                                        .icon(IconName::FolderOpen)
                                                        .tooltip("Open folder in File Explorer")
                                                        .on_click(move |_, _, cx| {
                                                            cx.open_with_system(&open_p);
                                                        }),
                                                    ),
                                            )
                                    }),
                                ))
                            })
                            // Excluded fuzzy "Possibly related" section
                            .when(!f.possibly_related.is_empty(), |col| {
                                col.child(
                                    v_flex()
                                        .gap_1()
                                        .pt_1()
                                        .border_t_1()
                                        .border_color(cx.theme().border)
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_medium()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.t("footprint-possibly-related")),
                                        )
                                        .children(f.possibly_related.iter().map(|rel| {
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(rel.clone())
                                        })),
                                )
                            })
                            .into_any_element()
                    } else {
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(state.t("footprint-scanning-one"))
                            .into_any_element()
                    }),
            ),
    )
}

fn bucket_legend_item(label: &str, bytes: u64, frac: f32, color: Hsla, cx: &App) -> Div {
    let pct = (frac * 100.0).round() as u32;
    h_flex()
        .gap_1p5()
        .items_center()
        .child(div().w(px(9.0)).h(px(9.0)).rounded(px(999.0)).bg(color))
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(cx.theme().foreground)
                .child(format!("{label}: {}", format_bytes(bytes))),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(format!("({pct}%)")),
        )
}
