use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::{AltairState, LibraryFilter, Screen};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Shared Ignored Packages & Skipped Versions manager rendered in Updates and Settings.
pub(crate) fn render_suppressed_updates_card(
    state: &AltairState,
    id_prefix: &str,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let ignored = &state.settings.ignored_packages;
    let skipped = &state.settings.skipped_versions;
    let total = ignored.len() + skipped.len();
    let pinned_count = state.settings.pinned_packages.len();
    let v_clear_all = view.clone();
    let v_pinned = view.clone();

    v_flex()
        .gap_3()
        .w_full()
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
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child("Ignored Packages & Skipped Versions"),
                                )
                                .child(badge_pill(
                                    &format!("{total}"),
                                    if total > 0 {
                                        cx.theme().warning
                                    } else {
                                        cx.theme().muted_foreground
                                    },
                                    if total > 0 {
                                        cx.theme().warning.opacity(0.16)
                                    } else {
                                        cx.theme().secondary
                                    },
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Ignored packages hide all future updates; skipped versions hide only that version until a newer release arrives."),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .when(pinned_count > 0, |this| {
                            this.child(
                                Button::new(SharedString::from(format!("{id_prefix}-view-pinned")))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Bookmark)
                                    .label(format!("Pinned in Library ({pinned_count})"))
                                    .tooltip("Jump to Library filtered to Pinned packages")
                                    .on_click(move |_, _, cx| {
                                        v_pinned.update(cx, |app, cx| {
                                            app.state.library_filter = LibraryFilter::Pinned;
                                            app.navigate(Screen::Library, cx);
                                        });
                                    }),
                            )
                        })
                        .when(total > 0, |this| {
                            this.child(
                                Button::new(SharedString::from(format!("{id_prefix}-restore-all")))
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::RotateCcw)
                                    .label("Restore All")
                                    .tooltip("Remove all ignored packages and skipped versions")
                                    .on_click(move |_, _, cx| {
                                        v_clear_all.update(cx, |app, cx| {
                                            app.clear_all_ignored_and_skipped(cx);
                                        });
                                    }),
                            )
                        }),
                ),
        )
        .child(if total == 0 {
            div()
                .p_3()
                .rounded(px(8.0))
                .bg(cx.theme().secondary)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("No packages or versions are currently ignored. Click 'Ignore' or 'Skip Version' in Updates—or 'Ignore Updates' in App Detail—to defer updates cleanly.")
                .into_any_element()
        } else {
            v_flex()
                .gap_2()
                .children(ignored.iter().enumerate().map(|(idx, pkg_id)| {
                    let inst = state.find_installed_by_package_id(pkg_id).cloned();
                    let display_name = inst
                        .as_ref()
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| pkg_id.clone());
                    let detail_meta = match inst.as_ref() {
                        Some(i) => match i.available_version.as_deref() {
                            Some(avail) if !avail.is_empty() && avail != i.installed_version => {
                                format!("{pkg_id} • v{} → v{avail} available", i.installed_version)
                            }
                            _ if !i.installed_version.is_empty() => {
                                format!("{pkg_id} • v{} installed", i.installed_version)
                            }
                            _ => pkg_id.clone(),
                        },
                        None => pkg_id.clone(),
                    };
                    let pkg_restore = pkg_id.clone();
                    let v_restore = view.clone();
                    let v_det = view.clone();

                    div()
                        .px_3()
                        .py_2()
                        .rounded(px(8.0))
                        .bg(cx.theme().secondary)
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
                                            h_flex()
                                                .gap_1p5()
                                                .items_center()
                                                .flex_wrap()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(display_name),
                                                )
                                                .child(badge_pill(
                                                    "Ignored (All Updates)",
                                                    cx.theme().warning,
                                                    cx.theme().warning.opacity(0.16),
                                                ))
                                                .when(inst.is_none(), |b| {
                                                    b.child(badge_pill(
                                                        "Not installed",
                                                        cx.theme().muted_foreground,
                                                        cx.theme().popover,
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(detail_meta),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .when_some(inst, |b, installed_app| {
                                            b.child(
                                                Button::new(SharedString::from(format!(
                                                    "{id_prefix}-ign-det-{idx}"
                                                )))
                                                .ghost()
                                                .xsmall()
                                                .label("Details")
                                                .tooltip("Open App Detail page")
                                                .on_click(move |_, _, cx| {
                                                    let inst = installed_app.clone();
                                                    v_det.update(cx, |app, cx| {
                                                        app.open_installed_app_detail(&inst, cx);
                                                    });
                                                }),
                                            )
                                        })
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "{id_prefix}-ign-restore-{idx}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::RotateCcw)
                                            .label("Restore")
                                            .tooltip("Re-enable update notifications and Updates list visibility")
                                            .on_click(move |_, _, cx| {
                                                let p = pkg_restore.clone();
                                                v_restore.update(cx, |app, cx| {
                                                    app.unignore_package(&p, cx);
                                                });
                                            }),
                                        ),
                                ),
                        )
                }))
                .children(skipped.iter().enumerate().map(|(idx, (pkg_id, ver))| {
                    let inst = state.find_installed_by_package_id(pkg_id).cloned();
                    let display_name = inst
                        .as_ref()
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| pkg_id.clone());
                    let detail_meta = match inst.as_ref() {
                        Some(i) if !i.installed_version.is_empty() => {
                            format!("{pkg_id} • v{} installed", i.installed_version)
                        }
                        _ => pkg_id.clone(),
                    };
                    let pkg_clear = pkg_id.clone();
                    let ver_clear = ver.clone();
                    let v_clear = view.clone();
                    let v_det = view.clone();

                    div()
                        .px_3()
                        .py_2()
                        .rounded(px(8.0))
                        .bg(cx.theme().secondary)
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
                                            h_flex()
                                                .gap_1p5()
                                                .items_center()
                                                .flex_wrap()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(display_name),
                                                )
                                                .child(badge_pill(
                                                    &format!("Skipped v{ver}"),
                                                    cx.theme().primary,
                                                    cx.theme().primary.opacity(0.14),
                                                ))
                                                .when(inst.is_none(), |b| {
                                                    b.child(badge_pill(
                                                        "Not installed",
                                                        cx.theme().muted_foreground,
                                                        cx.theme().popover,
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(detail_meta),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .when_some(inst, |b, installed_app| {
                                            b.child(
                                                Button::new(SharedString::from(format!(
                                                    "{id_prefix}-skip-det-{idx}"
                                                )))
                                                .ghost()
                                                .xsmall()
                                                .label("Details")
                                                .tooltip("Open App Detail page")
                                                .on_click(move |_, _, cx| {
                                                    let inst = installed_app.clone();
                                                    v_det.update(cx, |app, cx| {
                                                        app.open_installed_app_detail(&inst, cx);
                                                    });
                                                }),
                                            )
                                        })
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "{id_prefix}-skip-clear-{idx}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::RotateCcw)
                                            .label("Unskip")
                                            .tooltip("Clear this skipped version so it reappears in Updates")
                                            .on_click(move |_, _, cx| {
                                                let p = pkg_clear.clone();
                                                let v = ver_clear.clone();
                                                v_clear.update(cx, |app, cx| {
                                                    app.unskip_version(&p, &v, cx);
                                                });
                                            }),
                                        ),
                                ),
                        )
                }))
                .into_any_element()
        })
}
