use crate::app::AltairApp;
use crate::components::{
    badge_pill, installed_app_icon_with_cache, overflow_menu_button, selectable_hover_row,
};
use crate::state::AltairState;
use altair_core::{CardDensity, InstallScope, InstalledApp, PackageSourceKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[allow(clippy::too_many_arguments)]
fn build_update_row_menu(
    menu: PopupMenu,
    app: &InstalledApp,
    pkg_id: &str,
    avail: &str,
    avail_disp: &str,
    eff_src: PackageSourceKind,
    is_self_altair: bool,
    expanded_notes: bool,
    is_location_locked: bool,
    view: &Entity<AltairApp>,
) -> PopupMenu {
    let mut menu = menu.min_w(px(210.0));

    // Primary update action also accessible via context menu
    {
        let p = pkg_id.to_string();
        let n = app.name.clone();
        let v = view.clone();
        let lbl = if is_self_altair {
            "Self-Update Altair".to_string()
        } else if avail_disp.is_empty() {
            "Update Now".to_string()
        } else {
            format!("Update to v{avail_disp}")
        };
        menu = menu.item(PopupMenuItem::new(lbl).icon(IconName::ArrowUp).on_click(
            move |_, window, cx| {
                let p = p.clone();
                let n = n.clone();
                v.update(cx, |this, cx| {
                    this.enqueue_upgrade_raw(&n, &p, eff_src, window, cx);
                });
            },
        ));
    }

    // Release Notes
    {
        let p = pkg_id.to_string();
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new(if expanded_notes {
                "Hide Release Notes"
            } else {
                "Release Notes"
            })
            .icon(IconName::FileText)
            .on_click(move |_, _, cx| {
                let p = p.clone();
                v.update(cx, |this, cx| {
                    this.toggle_update_notes(&p, cx);
                });
            }),
        );
    }

    // Details
    {
        let inst = app.clone();
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new("App Details")
                .icon(IconName::Info)
                .on_click(move |_, _, cx| {
                    let inst = inst.clone();
                    v.update(cx, |this, cx| {
                        this.open_installed_app_detail(&inst, cx);
                    });
                }),
        );
    }

    if let Some(loc) = app.install_location.clone() {
        let loc_lock = loc.clone();
        let pkg_lock = pkg_id.to_string();
        let v_lock = view.clone();
        menu = menu
            .item(
                PopupMenuItem::new("Open Install Folder")
                    .icon(IconName::FolderOpen)
                    .on_click(move |_, _, cx| {
                        cx.open_with_system(std::path::Path::new(&loc));
                    }),
            )
            .item(
                PopupMenuItem::new(if is_location_locked {
                    "Unlock Install Location"
                } else {
                    "Lock Install Location"
                })
                .icon(IconName::Lock)
                .on_click(move |_, _, cx| {
                    let p = pkg_lock.clone();
                    let l = loc_lock.clone();
                    v_lock.update(cx, |this, cx| {
                        this.toggle_lock_app_location(&p, Some(l.as_str()), cx);
                    });
                }),
            );
    }

    menu = menu.separator();

    // Skip this version
    {
        let p = pkg_id.to_string();
        let av = avail.to_string();
        let v = view.clone();
        let lbl = if avail_disp.is_empty() {
            "Skip This Version".to_string()
        } else {
            format!("Skip Version v{avail_disp}")
        };
        menu = menu.item(
            PopupMenuItem::new(lbl)
                .icon(IconName::Ban)
                .on_click(move |_, _, cx| {
                    let p = p.clone();
                    let av = av.clone();
                    v.update(cx, |this, cx| {
                        this.skip_version(&p, &av, cx);
                    });
                }),
        );
    }

    // Ignore application
    {
        let p = pkg_id.to_string();
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new("Ignore Application")
                .icon(IconName::EyeOff)
                .on_click(move |_, _, cx| {
                    let p = p.clone();
                    v.update(cx, |this, cx| {
                        this.ignore_package(&p, cx);
                    });
                }),
        );
    }

    menu
}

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
            let inst_v = altair_core::normalize_display_version(&app.installed_version);
            let inst_disp = if inst_v.is_empty() { "?" } else { &inst_v };
            let avail_v = altair_core::normalize_display_version(&avail);
            let avail_disp = if avail_v.is_empty() { "?" } else { &avail_v };
            let name = app.name.clone();
            let src = app.source;
            let eff_src = app.effective_update_source();
            let dual_source = eff_src != src;
            let icon_path = app
                .catalog_slug
                .as_deref()
                .and_then(|slug| state.icon_paths.get(slug))
                .map(|p| p.as_path());
            let failed_task_id = state.latest_failed_task_for_installed(app).map(|t| t.id);
            let is_running = !is_self_altair && state.is_installed_app_running(app);
            let v_upd = view.clone();
            let v_admin = view.clone();
            let pkg1 = pkg_id.clone();
            let expanded_notes = state.expanded_update_notes.contains(&pkg_id);
            let notes_text = state.update_release_notes.get(&pkg_id).cloned();
            let loading_notes = state.loading_update_notes.as_deref() == Some(&pkg_id);
            let host_change = state.installer_host_change_for(&pkg_id).cloned();
            let is_location_locked = state
                .settings
                .package_options_for(&pkg_id)
                .or_else(|| {
                    app.catalog_slug
                        .as_deref()
                        .and_then(|s| state.settings.package_options_for(s))
                })
                .is_some_and(|o| o.lock_location);
            let is_selected = state.selected_update_ids.contains(&pkg_id);
            let pkg_chk = pkg_id.clone();
            let v_chk = view.clone();

            let scope_part = match app.install_scope {
                Some(InstallScope::Machine) => "All Users",
                Some(InstallScope::User) => "Per-User",
                None => "Default Scope",
            };
            let source_label = if dual_source {
                format!("{} → {}", src.display_name(), eff_src.display_name())
            } else {
                src.display_name().to_string()
            };

            let app_menu_overflow = app.clone();
            let pkg_menu_overflow = pkg_id.clone();
            let avail_menu_overflow = avail.clone();
            let avail_disp_overflow = avail_v.clone();
            let view_menu_overflow = view.clone();

            let app_menu_ctx = app.clone();
            let pkg_menu_ctx = pkg_id.clone();
            let avail_menu_ctx = avail.clone();
            let avail_disp_ctx = avail_v.clone();
            let view_menu_ctx = view.clone();

            let row_py = match state.settings.card_density {
                CardDensity::Compact => px(6.0),
                CardDensity::Comfortable => px(12.0),
                CardDensity::Spacious => px(16.0),
            };
            selectable_hover_row(SharedString::from(format!("upd-row-{pkg_id}")), is_selected, cx)
                .px_4()
                .py(row_py)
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
                                        .gap_0p5()
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            let inst = inst_title.clone();
                                            v_title.update(cx, |this, cx| {
                                                this.open_installed_app_detail(&inst, cx);
                                            });
                                        })
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .items_center()
                                                .flex_wrap()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(app.name.clone()),
                                                )
                                                .child(badge_pill(
                                                    &format!("v{inst_disp} → v{avail_disp}"),
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.16),
                                                ))
                                                .child(badge_pill(
                                                    &source_label,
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
                                                .when(is_running, |this| {
                                                    this.child(badge_pill(
                                                        "Running",
                                                        cx.theme().danger,
                                                        cx.theme().danger.opacity(0.16),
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
                                                .when_some(
                                                    app.is_non_system_drive()
                                                        .then(|| app.drive_letter())
                                                        .flatten(),
                                                    |this, drv| {
                                                        this.child(badge_pill(
                                                            &format!("{drv}\\"),
                                                            cx.theme().accent,
                                                            cx.theme().accent.opacity(0.14),
                                                        ))
                                                    },
                                                )
                                                .when(is_location_locked, |this| {
                                                    this.child(badge_pill(
                                                        "Locked",
                                                        cx.theme().success,
                                                        cx.theme().success.opacity(0.16),
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(format!(
                                                    "{pkg_id} • {} • {scope_part}",
                                                    app.installer_tech().display_label()
                                                )),
                                        )
                                })
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .flex_shrink_0()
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
                                                    .tooltip("Retry failed update with Administrator privileges")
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
                                                "Move to Activity Queue and apply this update"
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
                                        .child(overflow_menu_button(
                                            SharedString::from(format!("upd-more-{pkg_id}")),
                                            "More actions (Release Notes, Details, Skip Version, Ignore)",
                                            move |menu, _, _| {
                                                build_update_row_menu(
                                                    menu,
                                                    &app_menu_overflow,
                                                    &pkg_menu_overflow,
                                                    &avail_menu_overflow,
                                                    &avail_disp_overflow,
                                                    eff_src,
                                                    is_self_altair,
                                                    expanded_notes,
                                                    is_location_locked,
                                                    &view_menu_overflow,
                                                )
                                            },
                                        )),
                                ),
                        )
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
                .context_menu(move |menu, _, _| {
                    build_update_row_menu(
                        menu,
                        &app_menu_ctx,
                        &pkg_menu_ctx,
                        &avail_menu_ctx,
                        &avail_disp_ctx,
                        eff_src,
                        is_self_altair,
                        expanded_notes,
                        is_location_locked,
                        &view_menu_ctx,
                    )
                })
        }))
        .into_any_element()
}
