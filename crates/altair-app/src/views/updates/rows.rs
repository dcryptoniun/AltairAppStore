use crate::app::AltairApp;
use crate::components::{
    active_task_pill, badge_pill, installed_app_icon_with_cache, selectable_hover_row,
};
use crate::state::AltairState;
use altair_core::{InstallScope, InstalledApp};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_update_rows(
    state: &AltairState,
    updates: &[&InstalledApp],
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let can_elevate = !altair_pm::is_running_elevated();
    v_flex()
        .gap_2()
        .children(updates.iter().map(|&app| {
            let pkg_id = app.effective_package_id().to_string();
            let is_self_altair = app.is_altair_app();
            let avail = app.available_version.clone().unwrap_or_default();
            let name = app.name.clone();
            let src = app.source;
            let eff_src = app.effective_update_source();
            let dual_source = eff_src != src;
            let icon_path = app
                .catalog_slug
                .as_deref()
                .and_then(|slug| state.icon_paths.get(slug))
                .map(|p| p.as_path());
            let active_task = state.active_task_for_installed(app);
            let failed_task_id = state.latest_failed_task_for_installed(app).map(|t| t.id);
            let is_running = !is_self_altair && state.is_installed_app_running(app);
            let v_upd = view.clone();
            let v_admin = view.clone();
            let v_skip = view.clone();
            let v_ign = view.clone();
            let v_notes = view.clone();
            let v_det = view.clone();
            let inst_det = app.clone();
            let pkg1 = pkg_id.clone();
            let pkg2 = pkg_id.clone();
            let pkg3 = pkg_id.clone();
            let pkg4 = pkg_id.clone();
            let av2 = avail.clone();
            let expanded_notes = state.expanded_update_notes.contains(&pkg_id);
            let notes_text = state.update_release_notes.get(&pkg_id).cloned();
            let loading_notes = state.loading_update_notes.as_deref() == Some(&pkg_id);
            let host_change = state.installer_host_change_for(&pkg_id).cloned();
            let is_selected = state.selected_update_ids.contains(&pkg_id);
            let pkg_chk = pkg_id.clone();
            let v_chk = view.clone();

            selectable_hover_row(SharedString::from(format!("upd-row-{pkg_id}")), is_selected, cx)
                .px_4()
                .py_3()
                .rounded(px(10.0))
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .gap_3()
                                .child(
                                    Button::new(SharedString::from(format!(
                                        "upd-chk-{pkg_id}"
                                    )))
                                    .ghost()
                                    .xsmall()
                                    .icon(if is_selected {
                                        IconName::Check
                                    } else {
                                        IconName::Square
                                    })
                                    .tooltip(if is_selected {
                                        "Deselect from batch updates"
                                    } else {
                                        "Select for batch update or ignore"
                                    })
                                    .on_click(
                                        move |_, _, cx| {
                                            let k = pkg_chk.clone();
                                            v_chk.update(cx, |app, cx| {
                                                if !app.state.selected_update_ids.remove(&k) {
                                                    app.state.selected_update_ids.insert(k);
                                                }
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                                .child(installed_app_icon_with_cache(
                                    &app.name, icon_path, 32.0,
                                ))
                                .child({
                                    let v_title = view.clone();
                                    let inst_title = app.clone();
                                    v_flex()
                                        .id(SharedString::from(format!("upd-info-{pkg_id}")))
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1()
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            let inst = inst_title.clone();
                                            v_title.update(cx, |this, cx| {
                                                this.open_installed_app_detail(&inst, cx);
                                            });
                                        })
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .flex_wrap()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(app.name.clone()),
                                                )
                                                .child(badge_pill(
                                                    &format!(
                                                        "v{} → v{avail}",
                                                        if app.installed_version.is_empty() {
                                                            "?"
                                                        } else {
                                                            &app.installed_version
                                                        }
                                                    ),
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.16),
                                                ))
                                                .when_some(host_change, |this, hc| {
                                                    let warn_color = cx.theme().warning;
                                                    let tip = SharedString::from(format!(
                                                        "Installer host changed since the installed version.\nOld: {}\nNew: {}\n\nThis is usually harmless (the publisher moved hosting), but can also indicate a hijacked package manifest. Verify the new source before upgrading.",
                                                        hc.old_host, hc.new_host
                                                    ));
                                                    this.child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "upd-host-warn-{pkg_id}"
                                                            )))
                                                            .px_1p5()
                                                            .py(px(2.0))
                                                            .rounded(px(6.0))
                                                            .bg(warn_color.opacity(0.22))
                                                            .border_1()
                                                            .border_color(warn_color.opacity(0.65))
                                                            .text_color(warn_color)
                                                            .text_xs()
                                                            .font_bold()
                                                            .tooltip(move |window, cx| {
                                                                Tooltip::new(tip.clone())
                                                                    .build(window, cx)
                                                            })
                                                            .child("! Host Changed"),
                                                    )
                                                })
                                                .child(badge_pill(
                                                    &if dual_source {
                                                        format!(
                                                            "Installed via {} · Update via {}",
                                                            src.display_name(),
                                                            eff_src.display_name()
                                                        )
                                                    } else {
                                                        src.display_name().to_string()
                                                    },
                                                    if dual_source {
                                                        cx.theme().primary
                                                    } else {
                                                        cx.theme().muted_foreground
                                                    },
                                                    if dual_source {
                                                        cx.theme().primary.opacity(0.14)
                                                    } else {
                                                        cx.theme().secondary
                                                    },
                                                ))
                                                .child(badge_pill(
                                                    app.installer_tech().display_label(),
                                                    cx.theme().muted_foreground,
                                                    cx.theme().secondary,
                                                ))
                                                .when_some(app.install_scope, |this, sc| {
                                                    let label = match sc {
                                                        InstallScope::Machine => "All Users",
                                                        InstallScope::User => "Per-User",
                                                    };
                                                    this.child(badge_pill(
                                                        label,
                                                        cx.theme().muted_foreground,
                                                        cx.theme().secondary,
                                                    ))
                                                })
                                                .when(
                                                    can_elevate && app.likely_requires_admin(),
                                                    |this| {
                                                        this.child(badge_pill(
                                                            "Needs Admin",
                                                            cx.theme().warning,
                                                            cx.theme().warning.opacity(0.16),
                                                        ))
                                                    },
                                                )
                                                .when(is_self_altair, |this| {
                                                    this.child(badge_pill(
                                                        "Self-Update Handoff",
                                                        cx.theme().primary,
                                                        cx.theme().primary.opacity(0.16),
                                                    ))
                                                })
                                                .when(app.is_self_updating && !is_self_altair, |this| {
                                                    this.child(badge_pill(
                                                        "Self-Updater",
                                                        cx.theme().warning,
                                                        cx.theme().warning.opacity(0.16),
                                                    ))
                                                })
                                                .when(is_running, |this| {
                                                    this.child(badge_pill(
                                                        "Running",
                                                        cx.theme().danger,
                                                        cx.theme().danger.opacity(0.16),
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child({
                                                    let inst_v = altair_core::normalize_display_version(
                                                        &app.installed_version,
                                                    );
                                                    let inst_disp = if inst_v.is_empty() {
                                                        "?"
                                                    } else {
                                                        &inst_v
                                                    };
                                                    let avail_v =
                                                        altair_core::normalize_display_version(&avail);
                                                    if dual_source {
                                                        format!(
                                                            "{pkg_id} • Installed via {} • Update via {} • Current: v{inst_disp} • Update: v{avail_v}",
                                                            src.display_name(),
                                                            eff_src.display_name(),
                                                        )
                                                    } else {
                                                        format!(
                                                            "{pkg_id} • {} • Current: v{inst_disp} • Update: v{avail_v}",
                                                            src.display_name(),
                                                        )
                                                    }
                                                }),
                                        )
                                })
                                .child(if let Some(task) = active_task {
                                    h_flex().child(active_task_pill(task, cx))
                                } else {
                                    h_flex()
                                        .gap_1p5()
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "upd-det-{pkg_id}"
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .label("Details")
                                            .on_click(move |_, _, cx| {
                                                let inst = inst_det.clone();
                                                v_det.update(cx, |this, cx| {
                                                    this.open_installed_app_detail(&inst, cx);
                                                });
                                            }),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "upd-notes-{pkg_id}"
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .label(if expanded_notes {
                                                "Hide Notes"
                                            } else {
                                                "Release Notes"
                                            })
                                            .on_click(move |_, _, cx| {
                                                let p = pkg4.clone();
                                                v_notes.update(cx, |this, cx| {
                                                    this.toggle_update_notes(&p, cx)
                                                });
                                            }),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "upd-skip-{pkg_id}"
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .label("Skip Version")
                                            .on_click(move |_, _, cx| {
                                                let p = pkg2.clone();
                                                let v = av2.clone();
                                                v_skip.update(cx, |this, cx| {
                                                    this.skip_version(&p, &v, cx)
                                                });
                                            }),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "upd-ign-{pkg_id}"
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .label("Ignore")
                                            .on_click(move |_, _, cx| {
                                                let p = pkg3.clone();
                                                v_ign.update(cx, |this, cx| {
                                                    this.ignore_package(&p, cx)
                                                });
                                            }),
                                        )
                                        .when_some(
                                            failed_task_id.filter(|_| can_elevate),
                                            |this, ftid| {
                                                this.child(
                                                    Button::new(SharedString::from(format!(
                                                        "upd-admin-{pkg_id}"
                                                    )))
                                                    .outline()
                                                    .small()
                                                    .icon(IconName::ShieldCheck)
                                                    .label("Retry Admin")
                                                    .on_click(move |_, window, cx| {
                                                        v_admin.update(cx, |app, cx| {
                                                            app.retry_task_as_admin(
                                                                ftid, window, cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                            },
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "upd-go-{pkg_id}"
                                            )))
                                            .primary()
                                            .small()
                                            .icon(IconName::ArrowUp)
                                            .label(if is_self_altair {
                                                "Self-Update"
                                            } else {
                                                "Update"
                                            })
                                            .tooltip(if is_self_altair {
                                                "Uses Altair's safe verified self-updater (or Scoop detached handoff) instead of an in-process overwrite"
                                            } else {
                                                "Queue update for this package"
                                            })
                                            .on_click(move |_, window, cx| {
                                                let p = pkg1.clone();
                                                let n = name.clone();
                                                v_upd.update(cx, |this, cx| {
                                                    this.enqueue_upgrade_raw(
                                                        &n, &p, eff_src, window, cx,
                                                    )
                                                });
                                            }),
                                        )
                                }),
                        )
                        .when_some(active_task, |this, task| {
                            this.child(
                                Progress::new(SharedString::from(format!("upd-prog-{pkg_id}")))
                                    .loading(task.progress <= 0.5)
                                    .value(task.progress),
                            )
                        })
                        .when(expanded_notes, |this| {
                            this.child(
                                div()
                                    .p_3()
                                    .rounded(px(8.0))
                                    .bg(cx.theme().secondary)
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if loading_notes {
                                        "Loading release notes...".to_string()
                                    } else {
                                        notes_text.unwrap_or_else(|| {
                                            "No changelog notes published for this release."
                                                .to_string()
                                        })
                                    }),
                            )
                        }),
                )
        }))
        .into_any_element()
}
