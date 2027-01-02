use crate::app::AltairApp;
use crate::components::{
    badge_pill, ecosystem_pill, installed_app_icon_with_cache, overflow_menu_button,
    table_col_header, table_data_row, table_header_row, table_shell,
};
use crate::state::AltairState;
use altair_core::{CardDensity, InstallScope, InstalledApp, PackageSourceKind, format_bytes};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const UPD_COL_CHK: f32 = 28.0;
const UPD_COL_VER: f32 = 216.0;
const UPD_COL_FLAGS: f32 = 140.0;
const UPD_COL_SRC: f32 = 102.0;
const UPD_COL_SIZE: f32 = 82.0;
const UPD_COL_ACTION: f32 = 128.0;

/// Returns estimated bytes for an update row from `footprint_cache` or registry `estimated_size_kb`.
pub(super) fn update_row_bytes(state: &AltairState, app: &InstalledApp) -> u64 {
    let key = app.effective_package_id().to_ascii_lowercase();
    if let Some(fp) = state.footprint_cache.get(&key) {
        let b = fp.total_bytes();
        if b > 0 {
            return b;
        }
    }
    app.estimated_size_kb
        .map(|kb| kb.saturating_mul(1024))
        .unwrap_or(0)
}

/// Formats a rough human-readable download/install ETA for a batch of updates.
pub(super) fn format_update_eta(total_bytes: u64, count: usize) -> String {
    if count == 0 {
        return "—".to_string();
    }
    let dl_secs = (total_bytes as f64 / (15.0 * 1024.0 * 1024.0)).ceil() as u64;
    let total_secs = dl_secs + (count as u64) * 8;
    if total_secs < 60 {
        format!("~{total_secs}s")
    } else {
        let mins = total_secs.div_ceil(60);
        format!("~{mins} min")
    }
}

#[allow(clippy::too_many_arguments)]
fn build_update_row_menu(
    menu: PopupMenu,
    app: &InstalledApp,
    pkg_id: &str,
    avail: &str,
    avail_disp: &str,
    eff_src: PackageSourceKind,
    is_self_altair: bool,
    is_running: bool,
    expanded_notes: bool,
    is_location_locked: bool,
    view: &Entity<AltairApp>,
) -> PopupMenu {
    let mut menu = menu.min_w(px(215.0));

    // Primary update action also accessible via context menu
    {
        let p = pkg_id.to_string();
        let n = app.name.clone();
        let v = view.clone();
        let lbl = if is_self_altair {
            "Self-Update Altair".to_string()
        } else if avail_disp.is_empty() {
            "Update Now".to_string()
        } else if is_running {
            format!("Update to v{avail_disp} (Close App First)")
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
            format!("Skip v{avail_disp}")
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

    // Pin current version
    {
        let p = pkg_id.to_string();
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new("Pin Current Version")
                .icon(IconName::Pin)
                .on_click(move |_, _, cx| {
                    let p = p.clone();
                    v.update(cx, |this, cx| {
                        this.toggle_pin(&p, cx);
                    });
                }),
        );
    }

    // Ignore Application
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
    let all_keys: Vec<String> = updates
        .iter()
        .map(|a| a.effective_package_id().to_string())
        .collect();
    let all_selected = !all_keys.is_empty()
        && all_keys
            .iter()
            .all(|k| state.selected_update_ids.contains(k));
    let selected_rows: Vec<&InstalledApp> = updates
        .iter()
        .copied()
        .filter(|a| state.selected_update_ids.contains(a.effective_package_id()))
        .collect();
    let selected_count = selected_rows.len();
    let footer_rows: &[&InstalledApp] = if selected_count > 0 {
        &selected_rows
    } else {
        updates
    };
    let footer_bytes: u64 = footer_rows.iter().map(|a| update_row_bytes(state, a)).sum();
    let silent_count = updates
        .iter()
        .filter(|a| !a.likely_requires_admin())
        .count();
    let eta_text = format_update_eta(footer_bytes, footer_rows.len());

    let v_sel_all = view.clone();
    let v_footer_silent = view.clone();
    let v_footer_clear = view.clone();

    let hdr = table_header_row(cx)
        .child(
            h_flex()
                .w(px(UPD_COL_CHK))
                .flex_shrink_0()
                .justify_center()
                .child(
                    Button::new("upd-hdr-sel-all")
                        .ghost()
                        .xsmall()
                        .icon(if all_selected {
                            IconName::Check
                        } else {
                            IconName::Square
                        })
                        .tooltip(if all_selected {
                            "Clear selection"
                        } else {
                            "Select all visible updates"
                        })
                        .on_click(move |_, _, cx| {
                            let keys = all_keys.clone();
                            v_sel_all.update(cx, |app, cx| {
                                if all_selected {
                                    app.state.selected_update_ids.clear();
                                } else {
                                    for k in keys {
                                        app.state.selected_update_ids.insert(k);
                                    }
                                }
                                cx.notify();
                            });
                        }),
                ),
        )
        .child(table_col_header("App & Package ID", None, false))
        .child(table_col_header("Version Change", Some(UPD_COL_VER), false))
        .child(table_col_header(
            "Requirements & Badges",
            Some(UPD_COL_FLAGS),
            false,
        ))
        .child(table_col_header("Source", Some(UPD_COL_SRC), false))
        .child(table_col_header("Size", Some(UPD_COL_SIZE), true))
        .child(table_col_header("Action", Some(UPD_COL_ACTION), true));

    let footer = h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .flex_wrap()
        .gap_2()
        .px_4()
        .py_2()
        .bg(cx.theme().secondary.opacity(0.45))
        .border_t_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .flex_wrap()
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(cx.theme().foreground)
                        .child(if selected_count > 0 {
                            format!("{selected_count} selected")
                        } else if updates.len() == 1 {
                            "1 update ready".to_string()
                        } else {
                            format!("{} updates ready", updates.len())
                        }),
                )
                .when(footer_bytes > 0, |r| {
                    r.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("•  ~{} total download", format_bytes(footer_bytes))),
                    )
                })
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("•  Est. {eta_text}")),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .when(selected_count > 0, |r| {
                    r.child(
                        Button::new("upd-foot-clear")
                            .ghost()
                            .xsmall()
                            .label("Clear Selection")
                            .on_click(move |_, _, cx| {
                                v_footer_clear.update(cx, |app, cx| {
                                    app.state.selected_update_ids.clear();
                                    cx.notify();
                                });
                            }),
                    )
                })
                .when(selected_count == 0 && silent_count > 0, |r| {
                    r.child(
                        Button::new("upd-foot-silent")
                            .ghost()
                            .xsmall()
                            .icon(IconName::ShieldCheck)
                            .label(format!("Update Silent Only ({silent_count})"))
                            .tooltip("Update only user-scope apps that don't require a UAC prompt")
                            .on_click(move |_, _, cx| {
                                v_footer_silent.update(cx, |app, cx| {
                                    app.open_update_plan_silent(cx);
                                });
                            }),
                    )
                }),
        );

    table_shell(cx)
        .child(hdr)
        .children(updates.iter().enumerate().map(|(row_idx, &app)| {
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
            let v_notes = view.clone();
            let pkg1 = pkg_id.clone();
            let pkg_notes = pkg_id.clone();
            let expanded_notes = state.expanded_update_notes.contains(&pkg_id);
            let notes_text = state.update_release_notes.get(&pkg_id).cloned();
            let loading_notes = state.loading_update_notes.as_deref() == Some(&pkg_id);
            let host_change = state.installer_host_change_for(&pkg_id).cloned();
            let has_host_change = host_change.is_some();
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
            let row_bytes = update_row_bytes(state, app);
            let size_text = if row_bytes > 0 {
                format_bytes(row_bytes)
            } else {
                "—".to_string()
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
                CardDensity::Compact => px(7.0),
                CardDensity::Comfortable => px(10.0),
                CardDensity::Spacious => px(14.0),
            };

            // Stack long 4-part version strings vertically so they never overlap flags.
            let ver_single = format!("v{inst_disp} → v{avail_disp}");
            let ver_is_long = ver_single.chars().count() > 24;
            let ver_pill = if ver_is_long {
                v_flex()
                    .px_2()
                    .py(px(3.0))
                    .rounded(px(6.0))
                    .bg(cx.theme().accent.opacity(0.15))
                    .border_1()
                    .border_color(cx.theme().accent.opacity(0.28))
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(cx.theme().accent)
                            .truncate()
                            .child(format!("v{inst_disp}")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(cx.theme().accent)
                            .truncate()
                            .child(format!("→ v{avail_disp}")),
                    )
                    .into_any_element()
            } else {
                badge_pill(
                    &ver_single,
                    cx.theme().accent,
                    cx.theme().accent.opacity(0.15),
                )
                .into_any_element()
            };

            let needs_admin = can_elevate && app.likely_requires_admin();
            let admin_tip = if app.install_scope == Some(InstallScope::User) {
                "Installer is registered per-user, but its package manifest or install path requires Administrator privileges (UAC) during upgrade."
            } else {
                "Machine-wide / All-Users installer — Altair will run this update through altair-elevator.exe (UAC)."
            };
            let running_tip = "This app is currently running. Close it before upgrading, or open the ••• menu for update options.";

            table_data_row(
                SharedString::from(format!("upd-row-{pkg_id}")),
                is_selected,
                row_idx % 2 == 1,
                cx,
            )
            .px_4()
            .py(row_py)
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_3()
                            // Col 1: Checkbox
                            .child(
                                h_flex()
                                    .w(px(UPD_COL_CHK))
                                    .flex_shrink_0()
                                    .justify_center()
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
                                            "Select for batch update, skip, pin, or ignore"
                                        })
                                        .on_click(move |_, _, cx| {
                                            let k = pkg_chk.clone();
                                            v_chk.update(cx, |app, cx| {
                                                if !app.state.selected_update_ids.remove(&k) {
                                                    app.state.selected_update_ids.insert(k);
                                                }
                                                cx.notify();
                                            });
                                        }),
                                    ),
                            )
                            // Col 2: App & Package ID (flex_1)
                            .child({
                                let v_title = view.clone();
                                let inst_title = app.clone();
                                let drv_suffix = app
                                    .is_non_system_drive()
                                    .then(|| app.drive_letter())
                                    .flatten()
                                    .map(|d| format!(" • {d}\\"))
                                    .unwrap_or_default();
                                h_flex()
                                    .id(SharedString::from(format!("upd-info-{pkg_id}")))
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap_3()
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        let inst = inst_title.clone();
                                        v_title.update(cx, |this, cx| {
                                            this.open_installed_app_detail(&inst, cx);
                                        });
                                    })
                                    .child(installed_app_icon_with_cache(
                                        &app.name, icon_path, 32.0,
                                    ))
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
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
                                                    .text_color(cx.theme().muted_foreground)
                                                    .truncate()
                                                    .child(format!(
                                                        "{pkg_id} • {} • {scope_part}{drv_suffix}",
                                                        app.installer_tech().display_label()
                                                    )),
                                            ),
                                    )
                            })
                            // Col 3: Version Change + Release Notes trigger
                            .child(
                                v_flex()
                                    .w(px(UPD_COL_VER))
                                    .flex_shrink_0()
                                    .min_w_0()
                                    .items_start()
                                    .gap_1()
                                    .child(ver_pill)
                                    .child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "upd-notes-link-{pkg_id}"
                                            )))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(if expanded_notes {
                                                cx.theme().primary
                                            } else {
                                                cx.theme().muted_foreground
                                            })
                                            .hover(|s| s.text_color(cx.theme().primary))
                                            .on_click(move |_, _, cx| {
                                                let p = pkg_notes.clone();
                                                v_notes.update(cx, |this, cx| {
                                                    this.toggle_update_notes(&p, cx);
                                                });
                                            })
                                            .child(if expanded_notes {
                                                "− Hide Release Notes"
                                            } else {
                                                "+ Release Notes"
                                            }),
                                    ),
                            )
                            // Col 4: Requirements & Badges (stacked cleanly, never collides)
                            .child(
                                v_flex()
                                    .w(px(UPD_COL_FLAGS))
                                    .flex_shrink_0()
                                    .items_start()
                                    .gap_1()
                                    .when_some(host_change, |col, hc| {
                                        let warn_color = cx.theme().warning;
                                        let tip = SharedString::from(format!(
                                            "Installer host changed since the installed version.\nOld: {}\nNew: {}\n\nThis is usually harmless (the publisher moved hosting), but can also indicate a hijacked package manifest. Verify before upgrading.",
                                            hc.old_host, hc.new_host
                                        ));
                                        col.child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "upd-host-warn-{pkg_id}"
                                                )))
                                                .px_2()
                                                .py(px(2.0))
                                                .rounded(px(6.0))
                                                .bg(warn_color.opacity(0.20))
                                                .border_1()
                                                .border_color(warn_color.opacity(0.55))
                                                .text_color(warn_color)
                                                .text_xs()
                                                .font_semibold()
                                                .tooltip(move |window, cx| {
                                                    Tooltip::new(tip.clone()).build(window, cx)
                                                })
                                                .child("! Host Changed"),
                                        )
                                    })
                                    .when(is_running, |col| {
                                        let tip = SharedString::from(running_tip);
                                        col.child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "upd-run-flag-{pkg_id}"
                                                )))
                                                .tooltip(move |window, cx| {
                                                    Tooltip::new(tip.clone()).build(window, cx)
                                                })
                                                .child(badge_pill(
                                                    "Running",
                                                    cx.theme().danger,
                                                    cx.theme().danger.opacity(0.16),
                                                )),
                                        )
                                    })
                                    .when(needs_admin, |col| {
                                        let tip = SharedString::from(admin_tip);
                                        col.child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "upd-adm-flag-{pkg_id}"
                                                )))
                                                .tooltip(move |window, cx| {
                                                    Tooltip::new(tip.clone()).build(window, cx)
                                                })
                                                .child(badge_pill(
                                                    "Needs Admin",
                                                    cx.theme().warning,
                                                    cx.theme().warning.opacity(0.16),
                                                )),
                                        )
                                    })
                                    .when(is_self_altair, |col| {
                                        col.child(badge_pill(
                                            "Self-Update",
                                            cx.theme().primary,
                                            cx.theme().primary.opacity(0.15),
                                        ))
                                    })
                                    .when(app.is_self_updating && !is_self_altair, |col| {
                                        col.child(badge_pill(
                                            "Self-Updater",
                                            cx.theme().warning,
                                            cx.theme().warning.opacity(0.15),
                                        ))
                                    })
                                    .when(is_location_locked, |col| {
                                        col.child(badge_pill(
                                            "Locked",
                                            cx.theme().success,
                                            cx.theme().success.opacity(0.15),
                                        ))
                                    })
                                    .when(
                                        !has_host_change
                                            && !is_running
                                            && !needs_admin
                                            && !is_self_altair
                                            && !app.is_self_updating
                                            && !is_location_locked,
                                        |col| {
                                            col.child(badge_pill(
                                                "Silent",
                                                cx.theme().success,
                                                cx.theme().success.opacity(0.14),
                                            ))
                                        },
                                    ),
                            )
                            // Col 5: Source badge
                            .child(
                                h_flex()
                                    .w(px(UPD_COL_SRC))
                                    .flex_shrink_0()
                                    .items_center()
                                    .child(ecosystem_pill(&source_label, eff_src, dual_source, cx)),
                            )
                            // Col 6: Size (right-aligned)
                            .child(
                                div()
                                    .w(px(UPD_COL_SIZE))
                                    .flex_shrink_0()
                                    .text_right()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(if row_bytes > 0 {
                                        cx.theme().foreground
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .truncate()
                                    .child(size_text),
                            )
                            // Col 7: Demoted secondary Update button + Overflow
                            .child(
                                h_flex()
                                    .w(px(UPD_COL_ACTION))
                                    .flex_shrink_0()
                                    .justify_end()
                                    .items_center()
                                    .gap_1()
                                    .when_some(
                                        failed_task_id.filter(|_| can_elevate),
                                        |this, ftid| {
                                            this.child(
                                                Button::new(SharedString::from(format!(
                                                    "upd-admin-{pkg_id}"
                                                )))
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::ShieldCheck)
                                                .label("Retry")
                                                .tooltip("Retry failed update with Administrator privileges")
                                                .on_click(move |_, window, cx| {
                                                    v_admin.update(cx, |app, cx| {
                                                        app.retry_task_as_admin(ftid, window, cx);
                                                    });
                                                }),
                                            )
                                        },
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!(
                                            "upd-go-{pkg_id}"
                                        )))
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::ArrowUp)
                                        .label(if is_self_altair {
                                            "Self-Update"
                                        } else {
                                            "Update"
                                        })
                                        .tooltip(if is_self_altair {
                                            "Uses Altair's safe verified self-updater (or Scoop detached handoff)"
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
                                        "More actions (Release Notes, Details, Skip Version, Pin, Ignore)",
                                        move |menu, _, _| {
                                            build_update_row_menu(
                                                menu,
                                                &app_menu_overflow,
                                                &pkg_menu_overflow,
                                                &avail_menu_overflow,
                                                &avail_disp_overflow,
                                                eff_src,
                                                is_self_altair,
                                                is_running,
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
                                .bg(cx.theme().secondary.opacity(0.65))
                                .border_1()
                                .border_color(cx.theme().border.opacity(0.6))
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(if loading_notes {
                                    "Loading release notes...".to_string()
                                } else {
                                    notes_text.unwrap_or_else(|| {
                                        "No changelog notes published for this release.".to_string()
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
                    is_running,
                    expanded_notes,
                    is_location_locked,
                    &view_menu_ctx,
                )
            })
        }))
        .child(footer)
        .into_any_element()
}
