use super::contains_ascii_icase;
use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, active_task_pill, badge_pill,
    filter_chip_with_hint,
};
use crate::state::AltairState;
use altair_core::InstallScope;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_duplicates_body(
    state: &AltairState,
    view: Entity<AltairApp>,
    cleanup_panel: Option<AnyElement>,
    cx: &App,
) -> Div {
    let trimmed = state.search_text.trim();
    let needle = trimmed.as_bytes();
    let matching_groups: Vec<&altair_pm::DuplicateAppGroup> = state
        .duplicate_groups
        .iter()
        .filter(|g| {
            trimmed.is_empty()
                || contains_ascii_icase(&g.display_name, needle)
                || g.member_indices.iter().any(|&idx| {
                    state.installed.get(idx).is_some_and(|a| {
                        contains_ascii_icase(&a.name, needle) || contains_ascii_icase(&a.id, needle)
                    })
                })
        })
        .collect();
    let preserve = state.duplicate_preserve_appdata;
    let v_keep_data = view.clone();
    let v_scan_leftovers = view.clone();

    v_flex()
        .gap_4()
        .w_full()
        .when_some(cleanup_panel, |this, el| this.child(el))
        .child(
            div()
                .p_4()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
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
                                                .child("Duplicate Installations Advisor & AppData Safety"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("Choose which copy of each app to keep and whether shared %APPDATA% / user settings stay untouched when removing unwanted copies."),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .items_center()
                                        .child(filter_chip_with_hint(
                                            "dup-mode-preserve",
                                            "Keep AppData & Settings Intact (Recommended)",
                                            preserve,
                                            None,
                                            Some("Recommended: uninstalls the unwanted program binary only and skips deleting %APPDATA% / %LOCALAPPDATA% user settings needed by your kept copy"),
                                            cx,
                                            move |_, cx| {
                                                v_keep_data.update(cx, |app, cx| {
                                                    app.state.duplicate_preserve_appdata = true;
                                                    cx.notify();
                                                });
                                            },
                                        ))
                                        .child(filter_chip_with_hint(
                                            "dup-mode-clean",
                                            "Scan & Review Leftovers After Uninstall",
                                            !preserve,
                                            None,
                                            Some("Runs Clean Uninstall leftover scan after non-admin removals, cross-checking the surviving kept copy so shared folders are marked SharedCaution"),
                                            cx,
                                            move |_, cx| {
                                                v_scan_leftovers.update(cx, |app, cx| {
                                                    app.state.duplicate_preserve_appdata = false;
                                                    cx.notify();
                                                });
                                            },
                                        )),
                                ),
                        ),
                ),
        )
        .when(matching_groups.is_empty(), |this| {
            this.child(
                EmptyState::new(
                    "dup-empty-card",
                    if state.duplicate_groups.is_empty() {
                        IconName::CopyCheck
                    } else {
                        IconName::FunnelX
                    },
                    if state.duplicate_groups.is_empty() {
                        state.t("empty-duplicates-title")
                    } else {
                        state.t("empty-filtered-title")
                    },
                    if state.duplicate_groups.is_empty() {
                        state.t("empty-duplicates-desc")
                    } else {
                        state.t("empty-duplicates-filtered-desc")
                    },
                )
                .variant(EmptyStateVariant::Compact)
                .tone(if state.duplicate_groups.is_empty() {
                    EmptyStateTone::Success
                } else {
                    EmptyStateTone::Neutral
                })
                .reduced_motion(state.effective_reduced_motion())
                .render(cx),
            )
        })
        .children(matching_groups.into_iter().enumerate().map(|(g_idx, group)| {
            let group_key = group.group_key.clone();
            let v_dismiss = view.clone();
            let gk_dismiss = group_key.clone();
            let group_has_active = group.member_indices.iter().any(|&idx| {
                state
                    .installed
                    .get(idx)
                    .is_some_and(|m| state.active_task_for_installed(m).is_some())
            });
            div()
                .p_4()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    v_flex()
                        .gap_3()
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
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(format!(
                                                    "{} ({} copies)",
                                                    group.display_name,
                                                    group.member_indices.len()
                                                )),
                                        )
                                        .children(group.reasons.iter().map(|r| {
                                            badge_pill(
                                                r.label(),
                                                cx.theme().warning,
                                                cx.theme().warning.opacity(0.16),
                                            )
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("dup-dismiss-{g_idx}")))
                                        .outline()
                                        .small()
                                        .label("Not Duplicates")
                                        .tooltip("Dismiss this group for the current session if these are separate apps")
                                        .on_click(move |_, _, cx| {
                                            v_dismiss.update(cx, |app, cx| {
                                                app.dismiss_duplicate_group(&gk_dismiss, cx);
                                            });
                                        }),
                                ),
                        )
                        .children(group.member_indices.iter().enumerate().map(|(pos, &inst_idx)| {
                            let app = &state.installed[inst_idx];
                            let is_rec = pos == group.recommended_member_pos;
                            let scope_label = match app.install_scope {
                                Some(InstallScope::User) => "Per-User",
                                Some(InstallScope::Machine) => "All Users (Admin)",
                                None => "Scope Unspecified",
                            };
                            let trimmed_ver = app.installed_version.trim();
                            let ver_label = if trimmed_ver.is_empty() {
                                "Unknown version".to_string()
                            } else if trimmed_ver.starts_with(['<', '>', 'v', 'V', '~', '=']) {
                                trimmed_ver.to_string()
                            } else {
                                format!("v{trimmed_ver}")
                            };
                            let path_detail = app
                                .install_location
                                .as_deref()
                                .filter(|p| !p.trim().is_empty())
                                .map(|p| format!("{} • {p}", app.effective_package_id()))
                                .unwrap_or_else(|| app.effective_package_id().to_string());
                            let gk_keep = group_key.clone();
                            let v_keep = view.clone();
                            let v_rem = view.clone();
                            let v_det = view.clone();
                            let app_for_det = app.clone();
                            let active_task = state.active_task_for_installed(app);

                            div()
                                .p_3()
                                .rounded(px(10.0))
                                .bg(if is_rec {
                                    cx.theme().success.opacity(0.07)
                                } else {
                                    cx.theme().secondary.opacity(0.65)
                                })
                                .border_1()
                                .border_color(if is_rec {
                                    cx.theme().success.opacity(0.45)
                                } else {
                                    cx.theme().border
                                })
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_2p5()
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w(px(240.0))
                                                .gap_1()
                                                .child(
                                                    h_flex()
                                                        .gap_1p5()
                                                        .items_center()
                                                        .flex_wrap()
                                                        .child(badge_pill(
                                                            app.source.display_name(),
                                                            cx.theme().primary,
                                                            cx.theme().primary.opacity(0.14),
                                                        ))
                                                        .child(badge_pill(
                                                            &ver_label,
                                                            cx.theme().accent,
                                                            cx.theme().accent.opacity(0.14),
                                                        ))
                                                        .child(badge_pill(
                                                            scope_label,
                                                            cx.theme().muted_foreground,
                                                            cx.theme().popover,
                                                        ))
                                                        .when(is_rec, |row| {
                                                            row.child(badge_pill(
                                                                "Recommended to Keep",
                                                                cx.theme().success,
                                                                cx.theme().success.opacity(0.18),
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(path_detail),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .flex_wrap()
                                                .items_center()
                                                .when_some(active_task, |row, task| {
                                                    row.child(active_task_pill(task, cx))
                                                })
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "dup-det-{g_idx}-{pos}"
                                                    )))
                                                    .outline()
                                                    .small()
                                                    .label("Details")
                                                    .tooltip("Inspect this copy's package info, source, and options")
                                                    .on_click(move |_, _, cx| {
                                                        let inst = app_for_det.clone();
                                                        v_det.update(cx, |this, cx| {
                                                            let slug = this
                                                                .state
                                                                .register_installed_detail_app(&inst);
                                                            this.open_app_detail(&slug, cx);
                                                        });
                                                    }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "dup-rem-{g_idx}-{pos}"
                                                    )))
                                                    .danger()
                                                    .outline()
                                                    .small()
                                                    .disabled(group_has_active)
                                                    .icon(IconName::Trash)
                                                    .label(if active_task.is_some() {
                                                        "Queued"
                                                    } else {
                                                        "Remove Copy"
                                                    })
                                                    .tooltip(if group_has_active {
                                                        "An operation is already queued or running for this duplicate group"
                                                    } else {
                                                        "Uninstall only this copy while respecting your AppData safety mode above"
                                                    })
                                                    .on_click(move |_, window, cx| {
                                                        v_rem.update(cx, |app, cx| {
                                                            app.uninstall_duplicate_copy(
                                                                inst_idx, window, cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                                .child({
                                                    let btn = Button::new(SharedString::from(
                                                        format!("dup-keep-{g_idx}-{pos}"),
                                                    ))
                                                    .small()
                                                    .disabled(group_has_active)
                                                    .icon(IconName::Check)
                                                    .label(if group_has_active {
                                                        "In Queue"
                                                    } else {
                                                        "Keep This & Remove Other(s)"
                                                    })
                                                    .tooltip(if group_has_active {
                                                        "An operation is already queued or running for this duplicate group"
                                                    } else if preserve {
                                                        "Keep this copy and uninstall the other(s) with AppData & settings intact"
                                                    } else {
                                                        "Keep this copy, uninstall the other(s), and review safe leftovers"
                                                    })
                                                    .on_click(move |_, window, cx| {
                                                        v_keep.update(cx, |app, cx| {
                                                            app.resolve_duplicate_keep_copy(
                                                                &gk_keep, inst_idx, window, cx,
                                                            );
                                                        });
                                                    });
                                                    if is_rec { btn.primary() } else { btn.outline() }
                                                }),
                                        ),
                                )
                        })),
                )
        }))
}
