use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_deep_cleanup_panel(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Option<AnyElement> {
    use altair_pm::uninstaller::{ConfidenceTier, JunkCategory, JunkTarget};

    let preview = state.deep_cleanup_preview.as_ref()?;
    let show_risky = state.show_risky_leftovers;
    let selected_count = preview
        .items
        .iter()
        .filter(|i| i.selected && i.can_select())
        .count();
    let selected_mb = preview.total_selected_bytes as f64 / (1024.0 * 1024.0);
    let risky_count = preview
        .items
        .iter()
        .filter(|i| i.confidence.tier == ConfidenceTier::Bad)
        .count();

    let categories = [
        JunkCategory::FilesAndFolders,
        JunkCategory::InstallerCache,
        JunkCategory::PrefetchAndWer,
        JunkCategory::Registry,
        JunkCategory::ShortcutsAndStartup,
        JunkCategory::TasksAndServices,
    ];

    let v_safe = view.clone();
    let v_none = view.clone();
    let v_risky = view.clone();
    let v_dismiss = view.clone();
    let v_clean = view.clone();

    let title = if preview.dry_run {
        format!(
            "Dry-Run Leftover Preview — {} ({} candidates, nothing deleted)",
            preview.app_name,
            preview.items.len()
        )
    } else {
        format!(
            "Deep Leftover Review — {} ({} items)",
            preview.app_name,
            preview.items.len()
        )
    };

    let mut group_blocks = Vec::new();
    for cat in categories {
        let rows: Vec<(usize, &altair_pm::uninstaller::JunkItem)> = preview
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.category == cat
                    && (item.confidence.tier.visible_by_default()
                        || (show_risky && item.confidence.tier == ConfidenceTier::Bad))
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        group_blocks.push(
            v_flex()
                .gap_1p5()
                .child(
                    h_flex().gap_1p5().items_center().child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child(format!("{} ({})", cat.label(), rows.len())),
                    ),
                )
                .children(rows.into_iter().map(|(idx, item)| {
                    let (tier_fg, tier_bg) = match item.confidence.tier {
                        ConfidenceTier::VeryGood => {
                            (cx.theme().success, cx.theme().success.opacity(0.16))
                        }
                        ConfidenceTier::Good => {
                            (cx.theme().accent, cx.theme().accent.opacity(0.16))
                        }
                        ConfidenceTier::Questionable => {
                            (cx.theme().warning, cx.theme().warning.opacity(0.16))
                        }
                        ConfidenceTier::Bad => (cx.theme().danger, cx.theme().danger.opacity(0.16)),
                        ConfidenceTier::Protected => {
                            (cx.theme().muted_foreground, cx.theme().secondary)
                        }
                    };
                    let tip = SharedString::from(item.confidence.summary_tooltip());
                    let size_str = if item.size_bytes > 0 {
                        let kb = item.size_bytes as f64 / 1024.0;
                        let pfx = if item.size_incomplete { "≥ " } else { "" };
                        format!("{pfx}{kb:.1} KB")
                    } else {
                        String::new()
                    };
                    let v_chk = view.clone();
                    let open_target = match &item.target {
                        JunkTarget::FileOrDir(p) => Some(p.clone()),
                        _ => None,
                    };
                    let can_sel = item.can_select();
                    h_flex()
                        .id(SharedString::from(format!("deep-row-{idx}")))
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .p_2()
                        .rounded(px(8.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(if item.selected {
                            cx.theme().accent.opacity(0.45)
                        } else {
                            cx.theme().border
                        })
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_1()
                                .min_w_0()
                                .when(can_sel, |h| {
                                    h.child(
                                        Button::new(SharedString::from(format!("deep-chk-{idx}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(if item.selected {
                                                IconName::Check
                                            } else {
                                                IconName::Square
                                            })
                                            .on_click(move |_, _, cx| {
                                                v_chk.update(cx, |app, cx| {
                                                    app.toggle_deep_leftover_item(idx, cx);
                                                });
                                            }),
                                    )
                                })
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .items_center()
                                                .flex_wrap()
                                                .child(
                                                    h_flex()
                                                        .id(SharedString::from(format!(
                                                            "deep-why-{idx}"
                                                        )))
                                                        .child(badge_pill(
                                                            &format!(
                                                                "{} ({})",
                                                                item.confidence.tier.label(),
                                                                item.confidence.score
                                                            ),
                                                            tier_fg,
                                                            tier_bg,
                                                        ))
                                                        .tooltip(move |window, cx| {
                                                            Tooltip::new(tip.clone())
                                                                .build(window, cx)
                                                        }),
                                                )
                                                .when(item.requires_admin, |h| {
                                                    h.child(badge_pill(
                                                        "Admin",
                                                        cx.theme().primary,
                                                        cx.theme().primary.opacity(0.14),
                                                    ))
                                                })
                                                .when(!size_str.is_empty(), |h| {
                                                    h.child(badge_pill(
                                                        &size_str,
                                                        cx.theme().muted_foreground,
                                                        cx.theme().secondary,
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(item.target.display_path()),
                                        ),
                                ),
                        )
                        .when_some(open_target, |h, p| {
                            h.child(
                                Button::new(SharedString::from(format!("deep-open-{idx}")))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::FolderOpen)
                                    .tooltip("Open in File Explorer")
                                    .on_click(move |_, _, cx| {
                                        cx.open_with_system(&p);
                                    }),
                            )
                        })
                })),
        );
    }

    Some(
        div()
            .p_4()
            .rounded(px(12.0))
            .bg(cx.theme().secondary)
            .border_1()
            .border_color(if preview.dry_run {
                cx.theme().accent.opacity(0.55)
            } else {
                cx.theme().warning.opacity(0.6)
            })
            .child(
                v_flex()
                    .gap_2p5()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(title),
                                    )
                                    .when(preview.is_shared_runtime, |v| {
                                        v.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().warning)
                                                .child("Warning: detected as a Shared System Runtime — verify no other apps rely on these items."),
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .when(risky_count > 0, |h| {
                                        h.child(
                                            Button::new("deep-toggle-risky")
                                                .outline()
                                                .small()
                                                .label(if show_risky {
                                                    format!("Hide Risky ({risky_count})")
                                                } else {
                                                    format!("Show Risky ({risky_count})")
                                                })
                                                .on_click(move |_, _, cx| {
                                                    v_risky.update(cx, |app, cx| {
                                                        app.toggle_show_risky_leftovers(cx);
                                                    });
                                                }),
                                        )
                                    })
                                    .child(
                                        Button::new("deep-safe-only")
                                            .outline()
                                            .small()
                                            .label("Safe Only")
                                            .on_click(move |_, _, cx| {
                                                v_safe.update(cx, |app, cx| {
                                                    app.select_deep_leftovers_safe_only(cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("deep-none")
                                            .outline()
                                            .small()
                                            .label("Uncheck All")
                                            .on_click(move |_, _, cx| {
                                                v_none.update(cx, |app, cx| {
                                                    app.select_deep_leftovers_none(cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("deep-skip")
                                            .outline()
                                            .small()
                                            .label("Skip Cleanup")
                                            .on_click(move |_, _, cx| {
                                                v_dismiss.update(cx, |app, cx| {
                                                    app.state.deep_cleanup_preview = None;
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                    .when(!preview.dry_run && selected_count > 0, |h| {
                                        h.child(
                                            Button::new("deep-clean-go")
                                                .danger()
                                                .small()
                                                .icon(IconName::Trash)
                                                .label(format!(
                                                    "Backup & Clean ({selected_count} • {selected_mb:.2} MB)"
                                                ))
                                                .on_click(move |_, window, cx| {
                                                    v_clean.update(cx, |app, cx| {
                                                        app.apply_deep_leftover_cleanup(window, cx);
                                                    });
                                                }),
                                        )
                                    }),
                            ),
                    )
                    .child(v_flex().gap_2().children(group_blocks)),
            )
            .into_any_element(),
    )
}
