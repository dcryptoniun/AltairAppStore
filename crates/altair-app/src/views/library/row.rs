use crate::app::AltairApp;
use crate::components::{
    active_task_pill, badge_pill, installed_app_icon_with_cache, overflow_menu_button,
    selectable_hover_row,
};
use altair_core::{CardDensity, InstallScope, InstalledApp, PackageSourceKind, QueueTask};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

pub(super) struct LibraryRowProps<'a> {
    pub app: &'a InstalledApp,
    pub icon_path: Option<&'a Path>,
    pub selected: bool,
    pub favorited: bool,
    pub active_task: Option<&'a QueueTask>,
    pub failed_task_id: Option<u64>,
    pub is_running: bool,
    pub unmanaged_tip: &'static str,
    pub linked_github_repo: Option<&'a str>,
    pub is_pinned_custom: bool,
    pub is_location_locked: bool,
    pub footprint: Option<&'a altair_core::AppFootprint>,
    pub density: CardDensity,
    pub view: Entity<AltairApp>,
}

#[allow(clippy::too_many_arguments)]
fn build_library_row_menu(
    menu: PopupMenu,
    app: &InstalledApp,
    favorited: bool,
    has_upd: bool,
    task_active: bool,
    primary_is_launch: bool,
    linked_github_repo: Option<&str>,
    is_pinned_custom: bool,
    is_location_locked: bool,
    view: &Entity<AltairApp>,
) -> PopupMenu {
    let key = app.effective_package_id().to_string();
    let src = app.source;
    let eff_upd_src = app.effective_update_source();
    let avail_v =
        altair_core::normalize_display_version(app.available_version.as_deref().unwrap_or(""));

    let mut menu = menu.min_w(px(210.0));

    // Open Details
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

    // Storage Breakdown drawer
    {
        let k_fp = key.clone();
        let v_fp = view.clone();
        menu = menu.item(
            PopupMenuItem::new("Storage Breakdown…")
                .icon(IconName::HardDrive)
                .on_click(move |_, _, cx| {
                    let k = k_fp.clone();
                    v_fp.update(cx, |this, cx| {
                        this.open_footprint_drawer(k, cx);
                    });
                }),
        );
    }

    // Launch (always reachable from menu when primary button is Update/Active/Retry)
    if !primary_is_launch {
        let loc = app.install_location.clone();
        let nm = app.name.clone();
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new("Launch App")
                .icon(IconName::ExternalLink)
                .on_click(move |_, window, cx| {
                    let loc = loc.clone();
                    let nm = nm.clone();
                    v.update(cx, |this, cx| {
                        this.launch_app_from_library(loc, nm, window, cx);
                    });
                }),
        );
    }

    // Update (when actionable and not active)
    if has_upd && !task_active {
        let id = key.clone();
        let nm = app.name.clone();
        let v = view.clone();
        let lbl = if avail_v.is_empty() {
            "Update App".to_string()
        } else {
            format!("Update to v{avail_v}")
        };
        menu = menu.item(PopupMenuItem::new(lbl).icon(IconName::ArrowUp).on_click(
            move |_, window, cx| {
                v.update(cx, |this, cx| {
                    this.enqueue_upgrade_raw(&nm, &id, eff_upd_src, window, cx);
                });
            },
        ));
    }

    menu = menu.separator();

    // Favorite / Remove Favorite
    {
        let inst_fav = app.clone();
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new(if favorited {
                "Remove from Favorites"
            } else {
                "Add to Favorites"
            })
            .icon(IconName::Star)
            .on_click(move |_, _, cx| {
                let inst = inst_fav.clone();
                v.update(cx, |this, cx| this.toggle_favorite_installed(&inst, cx));
            }),
        );
    }

    // Pin / Unpin
    {
        let k = key.clone();
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new(if app.is_pinned {
                "Unpin Version"
            } else {
                "Pin Version"
            })
            .icon(IconName::Bookmark)
            .on_click(move |_, _, cx| {
                let k = k.clone();
                v.update(cx, |this, cx| this.toggle_pin(&k, cx));
            }),
        );
    }

    // Ignore / Restore Updates
    {
        let k = key.clone();
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new(if app.is_ignored {
                "Restore Updates (Unignore)"
            } else {
                "Ignore Updates"
            })
            .icon(if app.is_ignored {
                IconName::Eye
            } else {
                IconName::EyeOff
            })
            .on_click(move |_, _, cx| {
                let k = k.clone();
                v.update(cx, |this, cx| this.toggle_ignore_package(&k, cx));
            }),
        );
    }

    // Open Installation Folder & Lock/Preserve Location
    if let Some(loc) = app.install_location.clone() {
        let loc_lock = loc.clone();
        let pkg_lock = key.clone();
        let v_lock = view.clone();
        menu = menu.item(
            PopupMenuItem::new("Open Install Folder")
                .icon(IconName::FolderOpen)
                .on_click(move |_, _, cx| {
                    cx.open_with_system(Path::new(&loc));
                }),
        );
        menu = menu.item(
            PopupMenuItem::new(if is_location_locked {
                "Unlock Install Location"
            } else {
                "Lock / Preserve Install Location"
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

    // Allow unpinning manually added custom folder entries without touching files on disk
    if is_pinned_custom {
        let id_rm = app.id.clone();
        let loc_rm = app.install_location.clone();
        let nm_rm = app.name.clone();
        let v_rm = view.clone();
        menu = menu.item(
            PopupMenuItem::new("Unpin Custom Folder Entry")
                .icon(IconName::X)
                .on_click(move |_, _, cx| {
                    let id = id_rm.clone();
                    let loc = loc_rm.clone();
                    let nm = nm_rm.clone();
                    v_rm.update(cx, |this, cx| {
                        let removed = this.state.settings.remove_custom_app(&id)
                            || loc
                                .as_deref()
                                .is_some_and(|l| this.state.settings.remove_custom_app(l));
                        if removed {
                            this.state.save_settings();
                            this.push_toast(
                                None,
                                format!(
                                    "Unpinned custom entry '{nm}' from Library (files kept on disk)."
                                ),
                                Some(crate::toasts::ToastLevel::Info),
                                cx,
                            );
                            this.refresh_installed_inventory(true, cx);
                        }
                    });
                }),
        );
    }

    // GitHub tracking for Unmanaged (or already linked) apps
    if app.source == PackageSourceKind::Unknown || linked_github_repo.is_some() {
        let inst = app.clone();
        let v = view.clone();
        let label = if linked_github_repo.is_some() {
            "Manage GitHub Tracking…"
        } else {
            "Track via GitHub Releases…"
        };
        menu = menu.item(PopupMenuItem::new(label).icon(IconName::Github).on_click(
            move |_, window, cx| {
                let inst = inst.clone();
                v.update(cx, |this, cx| {
                    let slug = this.state.register_installed_detail_app(&inst);
                    let hint = this
                        .state
                        .suggested_github_hint_for(&inst)
                        .map(str::to_string);
                    let pkg = inst.effective_package_id().to_string();
                    this.state.detail_tab = crate::state::AppDetailTab::Sources;
                    this.sync_detail_github_input(&pkg, hint.as_deref(), window, cx);
                    this.open_app_detail(&slug, cx);
                });
            },
        ));
    }

    // Uninstall / Deep Uninstall — keep heuristic-only folder discoveries safe from accidental removal
    if !task_active && app.is_heuristic_discovery() {
        let p_hide = key;
        let v_hide = view.clone();
        menu = menu.separator().item(
            PopupMenuItem::new("Hide / Ignore Detected Folder")
                .icon(IconName::EyeOff)
                .on_click(move |_, _, cx| {
                    let p = p_hide.clone();
                    v_hide.update(cx, |this, cx| {
                        this.ignore_package(&p, cx);
                    });
                }),
        );
    } else if !task_active
        && (src != PackageSourceKind::Unknown
            || app.uninstall_command.is_some()
            || app.quiet_uninstall_command.is_some()
            || app.install_location.is_some())
    {
        let id = key;
        let nm = app.name.clone();
        let inst_deep = app.clone();
        let inst_force = app.clone();
        let v = view.clone();
        let v_deep = view.clone();
        let v_force = view.clone();
        menu = menu.separator();
        if src != PackageSourceKind::Unknown
            || app.uninstall_command.is_some()
            || app.quiet_uninstall_command.is_some()
        {
            menu = menu.item(
                PopupMenuItem::new("Uninstall…")
                    .icon(IconName::Trash)
                    .danger()
                    .on_click(move |_, window, cx| {
                        let id = id.clone();
                        let nm = nm.clone();
                        v.update(cx, |this, cx| {
                            this.enqueue_uninstall(&nm, &id, src, window, cx);
                        });
                    }),
            );
        }
        menu = menu
            .item(
                PopupMenuItem::new("Deep Uninstall / Options…")
                    .icon(IconName::TriangleAlert)
                    .danger()
                    .on_click(move |_, _, cx| {
                        let target = inst_deep.clone();
                        v_deep.update(cx, |this, cx| {
                            this.open_uninstall_confirm_modal(vec![target], false, cx);
                        });
                    }),
            )
            .item(
                PopupMenuItem::new("Force Uninstall (Scan Only)…")
                    .icon(IconName::ScanSearch)
                    .on_click(move |_, _, cx| {
                        let target = inst_force.clone();
                        v_force.update(cx, |this, cx| {
                            this.open_uninstall_confirm_modal(vec![target], true, cx);
                        });
                    }),
            );
    }

    menu
}

pub(super) fn render_library_row(props: LibraryRowProps<'_>, cx: &App) -> impl IntoElement {
    let LibraryRowProps {
        app,
        icon_path,
        selected,
        favorited,
        active_task,
        failed_task_id,
        is_running,
        unmanaged_tip,
        linked_github_repo,
        is_pinned_custom,
        is_location_locked,
        footprint,
        density,
        view,
    } = props;
    let key = app.effective_package_id().to_string();
    let inst_for_title = app.clone();
    let v_sel = view.clone();
    let v_title = view.clone();
    let v_upd = view.clone();
    let v_admin = view.clone();
    let v_launch = view.clone();
    let v_fp = view.clone();
    let key_sel = key.clone();
    let key_upd = key.clone();
    let key_fp = key.clone();
    let name_upd = app.name.clone();
    let name_launch = app.name.clone();
    let install_loc_launch = app.install_location.clone();
    let has_upd = app.has_pending_update();
    let src = app.source;
    let task_active = active_task.is_some();
    let primary_is_launch = !task_active && failed_task_id.is_none() && !has_upd;

    let row_pad_y = match density {
        CardDensity::Compact => px(6.0),
        CardDensity::Comfortable => px(10.0),
        CardDensity::Spacious => px(14.0),
    };

    let row_id = SharedString::from(format!("lib-row-{key}"));
    let menu_app_overflow = app.clone();
    let menu_linked_overflow = linked_github_repo.map(str::to_string);
    let menu_view_overflow = view.clone();

    let menu_app_ctx = app.clone();
    let menu_linked_ctx = linked_github_repo.map(str::to_string);
    let menu_view_ctx = view.clone();

    selectable_hover_row(row_id, selected, cx)
        .px_4()
        .py(row_pad_y)
        .rounded(px(10.0))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .gap_3()
                .child(
                    Button::new(SharedString::from(format!("lib-chk-{key}")))
                        .ghost()
                        .xsmall()
                        .icon(if selected {
                            IconName::Check
                        } else {
                            IconName::Square
                        })
                        .tooltip(if selected {
                            "Deselect from batch actions"
                        } else {
                            "Select for batch update, export, ignore, or uninstall"
                        })
                        .on_click(move |_, _, cx| {
                            let k = key_sel.clone();
                            v_sel.update(cx, |app, cx| {
                                if !app.state.selected_library_ids.remove(&k) {
                                    app.state.selected_library_ids.insert(k);
                                }
                                cx.notify();
                            });
                        }),
                )
                .child(installed_app_icon_with_cache(&app.name, icon_path, 34.0))
                .child(
                    v_flex()
                        .id(SharedString::from(format!("lib-info-{key}")))
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            let inst = inst_for_title.clone();
                            v_title.update(cx, |this, cx| {
                                this.open_installed_app_detail(&inst, cx);
                            });
                        })
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .truncate()
                                        .child(app.name.clone()),
                                )
                                .when(favorited, |this| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .font_bold()
                                            .text_color(cx.theme().warning)
                                            .child("★"),
                                    )
                                })
                                .when(has_upd && !task_active, |this| {
                                    let avail_v = altair_core::normalize_display_version(
                                        app.available_version.as_deref().unwrap_or(""),
                                    );
                                    this.child(badge_pill(
                                        &format!("Update v{avail_v}"),
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.16),
                                    ))
                                })
                                .when(is_running, |this| {
                                    this.child(badge_pill(
                                        "Running",
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.16),
                                    ))
                                })
                                .when(app.is_pinned, |this| {
                                    this.child(badge_pill(
                                        "Version Pinned",
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.16),
                                    ))
                                })
                                .when(app.is_ignored, |this| {
                                    this.child(badge_pill(
                                        "Ignored",
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.16),
                                    ))
                                })
                                .when(app.no_remove, |this| {
                                    this.child(badge_pill(
                                        "NoRemove",
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.14),
                                    ))
                                })
                                .when(app.is_self_updating, |this| {
                                    this.child(badge_pill(
                                        "Self-Updating",
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    ))
                                })
                                .when(
                                    matches!(
                                        app.installer_tech(),
                                        altair_core::InstallerTech::Msi
                                            | altair_core::InstallerTech::InnoSetup
                                            | altair_core::InstallerTech::Nsis
                                            | altair_core::InstallerTech::Msix
                                            | altair_core::InstallerTech::Portable
                                    ),
                                    |this| {
                                        this.child(badge_pill(
                                            app.installer_tech().display_label(),
                                            cx.theme().muted_foreground,
                                            cx.theme().secondary.opacity(0.7),
                                        ))
                                    },
                                )
                                .when_some(
                                    app.estimated_size_kb.filter(|&kb| kb >= 1024),
                                    |this, kb| {
                                        let mb = kb as f64 / 1024.0;
                                        this.child(badge_pill(
                                            &format!("{mb:.0} MB"),
                                            cx.theme().muted_foreground,
                                            cx.theme().secondary.opacity(0.55),
                                        ))
                                    },
                                )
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
                                })
                                .when(is_pinned_custom || app.id.starts_with("folder::"), |this| {
                                    let (label, fg, bg) = if is_pinned_custom {
                                        (
                                            "Pinned Folder".to_string(),
                                            cx.theme().accent,
                                            cx.theme().accent.opacity(0.14),
                                        )
                                    } else {
                                        let orig = app.detection_origin();
                                        let conf = app.detection_confidence();
                                        let fg = match conf {
                                            altair_core::DetectionConfidence::High => {
                                                cx.theme().success
                                            }
                                            altair_core::DetectionConfidence::Medium => {
                                                cx.theme().muted_foreground
                                            }
                                            altair_core::DetectionConfidence::Low => {
                                                cx.theme().warning
                                            }
                                        };
                                        (
                                            format!(
                                                "{} • {}",
                                                orig.display_label(),
                                                conf.display_label()
                                            ),
                                            fg,
                                            fg.opacity(0.14),
                                        )
                                    };
                                    this.child(badge_pill(&label, fg, bg))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child({
                                    let pub_str = if app.publisher.is_empty() {
                                        "Unknown publisher"
                                    } else {
                                        &app.publisher
                                    };
                                    let inst_v = altair_core::normalize_display_version(
                                        &app.installed_version,
                                    );
                                    let inst_disp = if inst_v.is_empty() { "—" } else { &inst_v };
                                    let id_str = app.effective_package_id();
                                    let scope_part = match app.install_scope {
                                        Some(InstallScope::Machine) => " • All Users",
                                        Some(InstallScope::User) => " • Per-User",
                                        None => "",
                                    };
                                    let eff_src = app.effective_update_source();
                                    let upd_via = if has_upd && eff_src != src {
                                        format!(" (via {})", eff_src.display_name())
                                    } else {
                                        String::new()
                                    };
                                    if has_upd {
                                        let avail_v = altair_core::normalize_display_version(
                                            app.available_version.as_deref().unwrap_or(""),
                                        );
                                        let avail_disp = if avail_v.is_empty() {
                                            "—"
                                        } else {
                                            &avail_v
                                        };
                                        format!(
                                            "{pub_str} • v{inst_disp} → v{avail_disp}{upd_via}{scope_part} • {id_str}"
                                        )
                                    } else if inst_v.is_empty() {
                                        format!("{pub_str} • —{scope_part} • {id_str}")
                                    } else {
                                        format!("{pub_str} • v{inst_v}{scope_part} • {id_str}")
                                    }
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .flex_shrink_0()
                        .when_some(
                            footprint
                                .filter(|fp| fp.has_large_cache())
                                .map(|fp| fp.cache_bytes),
                            |row, cb| {
                                let amber = Hsla::from(rgb(0xD9_77_06));
                                row.child(badge_pill(
                                    &format!("{} cache", altair_core::format_bytes(cb)),
                                    amber,
                                    amber.opacity(0.14),
                                ))
                            },
                        )
                        .child({
                            let (label, is_muted) = if let Some(fp) = footprint {
                                if fp.partial_access {
                                    (format!("{}*", altair_core::format_bytes(fp.total_bytes())), false)
                                } else {
                                    (altair_core::format_bytes(fp.total_bytes()), false)
                                }
                            } else if let Some(kb) = app.estimated_size_kb {
                                (
                                    format!("~{}", altair_core::format_bytes(kb.saturating_mul(1024))),
                                    true,
                                )
                            } else {
                                ("—".to_string(), true)
                            };
                            let tip_text = if let Some(fp) = footprint {
                                format!(
                                    "Click for Storage Breakdown — App: {}, Data: {}, Cache: {}{}",
                                    altair_core::format_bytes(fp.install_bytes),
                                    altair_core::format_bytes(fp.data_bytes),
                                    altair_core::format_bytes(fp.cache_bytes),
                                    if fp.partial_access {
                                        " (Partial — Admin for full size)"
                                    } else {
                                        ""
                                    }
                                )
                            } else {
                                "Click to inspect true 3-bucket Storage Breakdown (App, Data, Cache)"
                                    .to_string()
                            };
                            let tip = SharedString::from(tip_text);
                            div()
                                .id(SharedString::from(format!("lib-fp-{key}")))
                                .min_w(px(68.0))
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(6.0))
                                .cursor_pointer()
                                .text_xs()
                                .font_medium()
                                .text_right()
                                .text_color(if is_muted {
                                    cx.theme().muted_foreground
                                } else {
                                    cx.theme().foreground
                                })
                                .hover(|s| s.bg(cx.theme().secondary))
                                .tooltip(move |window, cx| {
                                    Tooltip::new(tip.clone()).build(window, cx)
                                })
                                .on_click(move |_, _, cx| {
                                    let k = key_fp.clone();
                                    v_fp.update(cx, |this, cx| {
                                        this.open_footprint_drawer(k, cx);
                                    });
                                })
                                .child(label)
                        })
                        .child(
                            if app.is_altair_app() && app.source == PackageSourceKind::GitHub {
                                let tip = SharedString::from(
                                    "Altair App Store — managed via built-in GitHub Releases self-updater",
                                );
                                h_flex()
                                    .id(SharedString::from(format!("lib-gh-tip-{key}")))
                                    .child(badge_pill(
                                        app.source.display_name(),
                                        cx.theme().primary,
                                        cx.theme().secondary,
                                    ))
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(tip.clone()).build(window, cx)
                                    })
                                    .into_any_element()
                            } else if let Some(repo) = linked_github_repo
                                && (app.source == PackageSourceKind::Unknown
                                    || app.effective_update_source() == PackageSourceKind::GitHub)
                            {
                                let owner_label = if app.source == PackageSourceKind::Unknown {
                                    "GitHub".to_string()
                                } else {
                                    format!("{} → GitHub", app.source.display_name())
                                };
                                let repo_tip = SharedString::from(format!(
                                    "Tracked via GitHub Releases ({repo}) — HTTPS API"
                                ));
                                h_flex()
                                    .id(SharedString::from(format!("lib-gh-tip-{key}")))
                                    .child(badge_pill(
                                        &owner_label,
                                        cx.theme().accent,
                                        cx.theme().secondary,
                                    ))
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(repo_tip.clone()).build(window, cx)
                                    })
                                    .into_any_element()
                            } else if app.source == PackageSourceKind::Unknown {
                                let why = SharedString::from(unmanaged_tip);
                                h_flex()
                                    .id(SharedString::from(format!("lib-unm-tip-{key}")))
                                    .child(badge_pill(
                                        app.source.display_name(),
                                        cx.theme().warning,
                                        cx.theme().secondary,
                                    ))
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(why.clone()).build(window, cx)
                                    })
                                    .into_any_element()
                            } else {
                                badge_pill(
                                    app.source.display_name(),
                                    cx.theme().primary,
                                    cx.theme().secondary,
                                )
                                .into_any_element()
                            },
                        )
                        .child(if let Some(task) = active_task {
                            active_task_pill(task, cx).into_any_element()
                        } else if let Some(ftid) = failed_task_id {
                            Button::new(SharedString::from(format!("lib-admin-{key}")))
                                .outline()
                                .xsmall()
                                .icon(IconName::ShieldCheck)
                                .label("Retry Admin")
                                .tooltip("Retry last failed operation with Administrator privileges")
                                .on_click(move |_, window, cx| {
                                    v_admin.update(cx, |app, cx| {
                                        app.retry_task_as_admin(ftid, window, cx);
                                    });
                                })
                                .into_any_element()
                        } else if has_upd {
                            let id = key_upd.clone();
                            let nm = name_upd.clone();
                            let inst_v =
                                altair_core::normalize_display_version(&app.installed_version);
                            let inst_disp = if inst_v.is_empty() { "?" } else { &inst_v };
                            let avail_v = altair_core::normalize_display_version(
                                app.available_version.as_deref().unwrap_or(""),
                            );
                            let eff_upd_src = app.effective_update_source();
                            Button::new(SharedString::from(format!("lib-upd-{key}")))
                                .primary()
                                .xsmall()
                                .icon(IconName::ArrowUp)
                                .label(format!("Update v{avail_v}"))
                                .tooltip(format!(
                                    "Update from v{inst_disp} to v{avail_v} via {}",
                                    eff_upd_src.display_name()
                                ))
                                .on_click(move |_, window, cx| {
                                    v_upd.update(cx, |this, cx| {
                                        this.enqueue_upgrade_raw(&nm, &id, eff_upd_src, window, cx)
                                    });
                                })
                                .into_any_element()
                        } else {
                            Button::new(SharedString::from(format!("lib-launch-{key}")))
                                .outline()
                                .xsmall()
                                .icon(IconName::ExternalLink)
                                .label("Launch")
                                .tooltip("Launch installed app executable or Start Menu shortcut")
                                .on_click(move |_, window, cx| {
                                    let loc = install_loc_launch.clone();
                                    let nm = name_launch.clone();
                                    v_launch.update(cx, |this, cx| {
                                        this.launch_app_from_library(loc, nm, window, cx)
                                    });
                                })
                                .into_any_element()
                        })
                        .child(overflow_menu_button(
                            SharedString::from(format!("lib-more-{key}")),
                            "More actions (Details, Pin, Ignore, Folder, Uninstall)",
                            move |menu, _, _| {
                                build_library_row_menu(
                                    menu,
                                    &menu_app_overflow,
                                    favorited,
                                    has_upd,
                                    task_active,
                                    primary_is_launch,
                                    menu_linked_overflow.as_deref(),
                                    is_pinned_custom,
                                    is_location_locked,
                                    &menu_view_overflow,
                                )
                            },
                        )),
                ),
        )
        .when_some(active_task, |this, task| {
            this.child(
                div().pt_2().child(
                    Progress::new(SharedString::from(format!("lib-prog-{key}")))
                        .loading(task.progress <= 0.5)
                        .value(task.progress),
                ),
            )
        })
        .context_menu(move |menu, _, _| {
            build_library_row_menu(
                menu,
                &menu_app_ctx,
                favorited,
                has_upd,
                task_active,
                primary_is_launch,
                menu_linked_ctx.as_deref(),
                is_pinned_custom,
                is_location_locked,
                &menu_view_ctx,
            )
        })
}
