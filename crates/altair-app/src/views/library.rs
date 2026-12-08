use crate::app::AltairApp;
use crate::components::{
    active_task_pill, badge_pill, filter_chip_with_hint, installed_app_icon_with_cache,
    loading_banner, sticky_page,
};
use crate::state::{AltairState, LibraryFilter};
use altair_core::{
    CardDensity, InstallScope, InstalledApp, PackageSourceKind, QueueTask, QueueTaskStatus,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

/// Screen 4: Library (Installed Apps, Adoption, Pinning, and Clean Uninstall Preview).
pub fn render_library(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let filtered = filtered_installed(state);
    let v_rescan = view.clone();
    let v_export = view.clone();
    let v_export_wg = view.clone();
    let v_export_ps1 = view.clone();

    let header = v_flex()
        .gap_3()
        .w_full()
        .when(state.scanning_inventory, |this| {
            this.child(loading_banner(
                "Scanning WinGet, Scoop, Chocolatey, and Windows Registry...",
                cx,
            ))
        })
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child("Installed Library"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} shown ({} total detected on Windows){}",
                                    filtered.len(),
                                    state.installed.len(),
                                    state
                                        .last_refresh_at
                                        .as_deref()
                                        .map(|t| format!(" • Last refreshed {t}"))
                                        .unwrap_or_default()
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("lib-export")
                                .outline()
                                .small()
                                .icon(IconName::Download)
                                .label("Export Bundle")
                                .tooltip("Save your installed apps as a shareable .toml snapshot")
                                .on_click(move |_, window, cx| {
                                    v_export.update(cx, |app, cx| {
                                        app.export_pc_bundle(false, window, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("lib-export-wg")
                                .outline()
                                .small()
                                .icon(IconName::FileCode)
                                .label("WinGet JSON")
                                .tooltip("Export detected WinGet apps as a native winget import JSON file")
                                .on_click(move |_, window, cx| {
                                    v_export_wg.update(cx, |app, cx| {
                                        app.export_winget_json(false, window, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("lib-export-ps1")
                                .outline()
                                .small()
                                .icon(IconName::Terminal)
                                .label(".ps1 Script")
                                .tooltip("Export a standalone PowerShell bootstrap install script")
                                .on_click(move |_, window, cx| {
                                    v_export_ps1.update(cx, |app, cx| {
                                        app.export_powershell_script(false, window, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("lib-rescan")
                                .primary()
                                .small()
                                .icon(IconName::RefreshCw)
                                .loading(state.scanning_inventory)
                                .label(if state.scanning_inventory {
                                    "Refreshing..."
                                } else {
                                    "Refresh Inventory"
                                })
                                .tooltip(
                                    "Rescan Windows Registry, WinGet, Scoop, and Chocolatey (F5)",
                                )
                                .on_click(move |_, _, cx| {
                                    v_rescan.update(cx, |app, cx| {
                                        app.refresh_installed_inventory(true, cx)
                                    });
                                }),
                        ),
                ),
        )
        // Sticky filter pills & bulk selection bar
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(lib_filter_chip(
                            "All",
                            "Show all detected installed Windows apps",
                            LibraryFilter::All,
                            state,
                            view.clone(),
                            cx,
                        ))
                        .child(lib_filter_chip(
                            "Managed (WinGet/Scoop)",
                            "Apps managed by WinGet, Scoop, or Chocolatey",
                            LibraryFilter::Managed,
                            state,
                            view.clone(),
                            cx,
                        ))
                        .child(lib_filter_chip(
                            "Unmanaged / Adoptable",
                            "Apps found in Windows Registry without package-manager tracking",
                            LibraryFilter::Unmanaged,
                            state,
                            view.clone(),
                            cx,
                        ))
                        .child(lib_filter_chip(
                            "Pinned",
                            "Apps pinned so automatic updates are skipped",
                            LibraryFilter::Pinned,
                            state,
                            view.clone(),
                            cx,
                        ))
                        .child(lib_filter_chip(
                            "Ignored",
                            "Apps hidden from update notifications and the Updates view",
                            LibraryFilter::Ignored,
                            state,
                            view.clone(),
                            cx,
                        ))
                        .child(lib_filter_chip(
                            "Self-Updating",
                            "Apps that update themselves (e.g., Discord, VS Code)",
                            LibraryFilter::SelfUpdating,
                            state,
                            view.clone(),
                            cx,
                        )),
                )
                .when(!state.selected_library_ids.is_empty(), |this| {
                    let count = state.selected_library_ids.len();
                    let v_clr = view.clone();
                    let v_bupd = view.clone();
                    let v_bexp = view.clone();
                    let v_bexp_wg = view.clone();
                    let v_bexp_ps1 = view.clone();
                    let v_bign = view.clone();
                    let v_buninst = view.clone();
                    this.child(
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .items_center()
                            .child(badge_pill(
                                &format!("{count} selected"),
                                cx.theme().primary,
                                cx.theme().primary.opacity(0.16),
                            ))
                            .child(
                                Button::new("lib-sel-upd")
                                    .primary()
                                    .xsmall()
                                    .label("Update Selected")
                                    .tooltip("Queue updates for all selected apps")
                                    .on_click(move |_, window, cx| {
                                        v_bupd.update(cx, |app, cx| {
                                            app.enqueue_selected_updates(window, cx)
                                        });
                                    }),
                            )
                            .child(
                                Button::new("lib-sel-export")
                                    .outline()
                                    .xsmall()
                                    .label("Export Selected")
                                    .tooltip("Export only checked apps into a custom .toml bundle")
                                    .on_click(move |_, window, cx| {
                                        v_bexp.update(cx, |app, cx| {
                                            app.export_pc_bundle(true, window, cx)
                                        });
                                    }),
                            )
                            .child(
                                Button::new("lib-sel-wg")
                                    .outline()
                                    .xsmall()
                                    .label("WinGet JSON")
                                    .tooltip("Export selected WinGet apps as a native winget import JSON")
                                    .on_click(move |_, window, cx| {
                                        v_bexp_wg.update(cx, |app, cx| {
                                            app.export_winget_json(true, window, cx)
                                        });
                                    }),
                            )
                            .child(
                                Button::new("lib-sel-ps1")
                                    .outline()
                                    .xsmall()
                                    .label(".ps1 Script")
                                    .tooltip("Export selected apps as a PowerShell bootstrap script")
                                    .on_click(move |_, window, cx| {
                                        v_bexp_ps1.update(cx, |app, cx| {
                                            app.export_powershell_script(true, window, cx)
                                        });
                                    }),
                            )
                            .child(
                                Button::new("lib-sel-ign")
                                    .outline()
                                    .xsmall()
                                    .label("Ignore Selected")
                                    .tooltip("Add selected apps to the Updates ignore list")
                                    .on_click(move |_, _window, cx| {
                                        v_bign.update(cx, |app, cx| {
                                            app.ignore_selected_library(cx)
                                        });
                                    }),
                            )
                            .child(
                                Button::new("lib-sel-uninst")
                                    .danger()
                                    .ghost()
                                    .xsmall()
                                    .label("Uninstall Selected")
                                    .tooltip("Queue uninstalls for all selected apps")
                                    .on_click(move |_, window, cx| {
                                        v_buninst.update(cx, |app, cx| {
                                            app.enqueue_selected_uninstalls(window, cx)
                                        });
                                    }),
                            )
                            .child(
                                Button::new("lib-sel-clear")
                                    .ghost()
                                    .xsmall()
                                    .label("Clear")
                                    .tooltip("Clear current selection")
                                    .on_click(move |_, _, cx| {
                                        v_clr.update(cx, |app, cx| {
                                            app.state.selected_library_ids.clear();
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                }),
        );

    let body = v_flex()
        .gap_3()
        .w_full()
        // Leftover Cleanup Preview Banner if active
        .when_some(state.cleanup_preview.as_ref(), |this, (app_name, entries)| {
            let v_close = view.clone();
            let v_clean = view.clone();
            let total_mb = entries.iter().map(|e| e.size_bytes).sum::<u64>() as f64 / (1024.0 * 1024.0);
            this.child(
                div()
                    .p_4()
                    .rounded(px(12.0))
                    .bg(cx.theme().secondary)
                    .border_1()
                    .border_color(cx.theme().warning.opacity(0.6))
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(format!(
                                                "Clean Uninstall Assistant — {} leftover folder(s) for {app_name} ({total_mb:.2} MB)",
                                                entries.len()
                                            )),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .child(
                                                Button::new("clean-dismiss")
                                                    .ghost()
                                                    .xsmall()
                                                    .label("Dismiss")
                                                    .on_click(move |_, _, cx| {
                                                        v_close.update(cx, |app, cx| {
                                                            app.state.cleanup_preview = None;
                                                            cx.notify();
                                                        });
                                                    }),
                                            )
                                            .when(!entries.is_empty(), |b| {
                                                b.child(
                                                    Button::new("clean-confirm")
                                                        .danger()
                                                        .xsmall()
                                                        .label("Delete Leftovers")
                                                        .on_click(move |_, window, cx| {
                                                            v_clean.update(cx, |app, cx| {
                                                                app.delete_previewed_leftovers(window, cx)
                                                            });
                                                        }),
                                                )
                                            }),
                                    ),
                            )
                            .children(entries.iter().map(|e| {
                                let size_kb = e.size_bytes as f64 / 1024.0;
                                let prefix = if e.size_incomplete { "at least " } else { "" };
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "• [{}] {} ({prefix}{size_kb:.1} KB)",
                                        e.confidence.label(),
                                        e.path.display(),
                                    ))
                            })),
                    ),
            )
        })
        // Rows
        .child({
            let can_elevate = !altair_pm::is_running_elevated();
            let has_active_queue = state.queue.iter().any(|t| t.status.is_active());
            let has_failed_queue = can_elevate
                && state
                    .queue
                    .iter()
                    .any(|t| t.status == QueueTaskStatus::Failed);
            v_flex()
                .gap_1p5()
                .children(filtered.into_iter().take(150).map(|app| {
                    let key = app.winget_id.as_deref().unwrap_or(&app.id);
                    let selected = state.selected_library_ids.contains(key);
                    let active_task = if has_active_queue {
                        state.active_task_for_installed(app)
                    } else {
                        None
                    };
                    let failed_task_id = if has_failed_queue {
                        state.latest_failed_task_for_installed(app).map(|t| t.id)
                    } else {
                        None
                    };
                    let icon_path = app
                        .catalog_slug
                        .as_deref()
                        .and_then(|slug| state.icon_paths.get(slug))
                        .map(|p| p.as_path());
                    let is_running = state.is_installed_app_running(app);
                    render_library_row(
                        app,
                        icon_path,
                        selected,
                        active_task,
                        failed_task_id,
                        is_running,
                        state.settings.card_density,
                        view.clone(),
                        cx,
                    )
                }))
        });

    sticky_page(header, body, cx)
}

fn lib_filter_chip(
    label: &str,
    hint: &str,
    filter: LibraryFilter,
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let active = state.library_filter == filter;
    filter_chip_with_hint(
        &format!("lib-flt-{filter:?}"),
        label,
        active,
        None,
        Some(hint),
        cx,
        move |_, cx| {
            view.update(cx, |app, cx| {
                app.state.library_filter = filter;
                cx.notify();
            });
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn render_library_row(
    app: &InstalledApp,
    icon_path: Option<&Path>,
    selected: bool,
    active_task: Option<&QueueTask>,
    failed_task_id: Option<u64>,
    is_running: bool,
    density: CardDensity,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let key = app.winget_id.clone().unwrap_or_else(|| app.id.clone());
    let inst_for_title = app.clone();
    let inst_for_btn = app.clone();
    let v_sel = view.clone();
    let v_title = view.clone();
    let v_det = view.clone();
    let v_upd = view.clone();
    let v_admin = view.clone();
    let v_pin = view.clone();
    let v_unign = view.clone();
    let v_uninst = view.clone();
    let v_clean = view.clone();
    let key_sel = key.clone();
    let key_upd = key.clone();
    let key_pin = key.clone();
    let key_unign = key.clone();
    let key_uninst = key.clone();
    let name_upd = app.name.clone();
    let name_launch = app.name.clone();
    let name_uninst = app.name.clone();
    let name_clean = app.name.clone();
    let pub_clean = app.publisher.clone();
    let install_loc = app.install_location.clone();
    let install_loc_launch = app.install_location.clone();
    let v_launch = view.clone();
    let has_upd = app.has_pending_update();
    let src = app.source;

    let row_pad_y = match density {
        CardDensity::Compact => px(6.0),
        CardDensity::Comfortable => px(10.0),
        CardDensity::Spacious => px(14.0),
    };

    div()
        .px_4()
        .py(row_pad_y)
        .rounded(px(10.0))
        .bg(if selected {
            cx.theme().secondary
        } else {
            cx.theme().popover
        })
        .border_1()
        .border_color(if selected {
            cx.theme().primary.opacity(0.6)
        } else {
            cx.theme().border
        })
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
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .truncate()
                                        .child(app.name.clone()),
                                )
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
                                .when(has_upd, |this| {
                                    let inst_v = if app.installed_version.is_empty() {
                                        "?"
                                    } else {
                                        &app.installed_version
                                    };
                                    let avail_v = app.available_version.as_deref().unwrap_or("");
                                    this.child(badge_pill(
                                        &format!("Update: v{inst_v} → v{avail_v}"),
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.16),
                                    ))
                                })
                                .when(app.is_pinned, |this| {
                                    this.child(badge_pill(
                                        "Pinned",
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
                                .when(app.is_self_updating, |this| {
                                    this.child(badge_pill(
                                        "Self-Updating",
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    ))
                                })
                                .when(is_running, |this| {
                                    this.child(badge_pill(
                                        "Running",
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.16),
                                    ))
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
                                    let inst_v = if app.installed_version.is_empty() {
                                        "—"
                                    } else {
                                        &app.installed_version
                                    };
                                    let id_str = app.winget_id.as_deref().unwrap_or(&app.id);
                                    if has_upd {
                                        let avail_v =
                                            app.available_version.as_deref().unwrap_or("—");
                                        format!(
                                            "{pub_str} • Installed: v{inst_v} • Update: v{avail_v} • {id_str}"
                                        )
                                    } else {
                                        format!("{pub_str} • Installed: v{inst_v} • {id_str}")
                                    }
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(badge_pill(
                            app.source.display_name(),
                            if app.source == PackageSourceKind::Unknown {
                                cx.theme().warning
                            } else {
                                cx.theme().primary
                            },
                            cx.theme().secondary,
                        ))
                        .when_some(active_task, |this, task| {
                            this.child(active_task_pill(task, cx))
                        })
                        .when(active_task.is_none() && has_upd, |this| {
                            let id = key_upd.clone();
                            let nm = name_upd.clone();
                            let inst_v = if app.installed_version.is_empty() {
                                "?"
                            } else {
                                &app.installed_version
                            };
                            let avail_v = app.available_version.as_deref().unwrap_or("");
                            this.child(
                                Button::new(SharedString::from(format!("lib-upd-{key}")))
                                    .primary()
                                    .xsmall()
                                    .icon(IconName::ArrowUp)
                                    .label(format!("Update v{avail_v}"))
                                    .tooltip(format!("Update from v{inst_v} to v{avail_v}"))
                                    .on_click(move |_, window, cx| {
                                        v_upd.update(cx, |this, cx| {
                                            this.enqueue_upgrade_raw(&nm, &id, src, window, cx)
                                        });
                                    }),
                            )
                        })
                        .when_some(
                            failed_task_id.filter(|_| active_task.is_none()),
                            |this, ftid| {
                                this.child(
                                    Button::new(SharedString::from(format!("lib-admin-{key}")))
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::ShieldCheck)
                                        .label("Retry Admin")
                                        .on_click(move |_, window, cx| {
                                            v_admin.update(cx, |app, cx| {
                                                app.retry_task_as_admin(ftid, window, cx);
                                            });
                                        }),
                                )
                            },
                        )
                        .when_some(install_loc, |this, loc| {
                            this.child(
                                Button::new(SharedString::from(format!("lib-dir-{key}")))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::FolderOpen)
                                    .tooltip("Open install location in File Explorer")
                                    .on_click(move |_, _, cx| {
                                        cx.open_with_system(Path::new(&loc));
                                    }),
                            )
                        })
                        .child(
                            Button::new(SharedString::from(format!("lib-launch-{key}")))
                                .ghost()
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
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("lib-open-{key}")))
                                .ghost()
                                .xsmall()
                                .label("Details")
                                .tooltip("Open full App Detail page")
                                .on_click(move |_, _, cx| {
                                    let inst = inst_for_btn.clone();
                                    v_det.update(cx, |this, cx| {
                                        this.open_installed_app_detail(&inst, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("lib-pin-{key}")))
                                .ghost()
                                .xsmall()
                                .label(if app.is_pinned { "Unpin" } else { "Pin" })
                                .tooltip(if app.is_pinned {
                                    "Unpin version so future updates appear"
                                } else {
                                    "Pin current version to prevent updates"
                                })
                                .on_click(move |_, _, cx| {
                                    let k = key_pin.clone();
                                    v_pin.update(cx, |this, cx| this.toggle_pin(&k, cx));
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("lib-ign-{key}")))
                                .when(app.is_ignored, |b| b.outline().icon(IconName::RotateCcw))
                                .when(!app.is_ignored, |b| b.ghost())
                                .xsmall()
                                .label(if app.is_ignored { "Unignore" } else { "Ignore" })
                                .tooltip(if app.is_ignored {
                                    "Restore update notifications and Updates list visibility"
                                } else {
                                    "Hide future update notifications for this app"
                                })
                                .on_click(move |_, _, cx| {
                                    let id = key_unign.clone();
                                    v_unign
                                        .update(cx, |this, cx| this.toggle_ignore_package(&id, cx));
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("lib-clean-{key}")))
                                .ghost()
                                .xsmall()
                                .label("Scan Leftovers")
                                .tooltip("Scan AppData/ProgramData for leftover app folders")
                                .on_click(move |_, _, cx| {
                                    let n = name_clean.clone();
                                    let p = pub_clean.clone();
                                    v_clean
                                        .update(cx, |this, cx| this.preview_leftovers(&n, &p, cx));
                                }),
                        )
                        .when(
                            active_task.is_none() && src != PackageSourceKind::Unknown,
                            |this| {
                                this.child(
                                    Button::new(SharedString::from(format!("lib-uninst-{key}")))
                                        .danger()
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Trash)
                                        .tooltip("Uninstall package cleanly")
                                        .on_click(move |_, window, cx| {
                                            let id = key_uninst.clone();
                                            let nm = name_uninst.clone();
                                            v_uninst.update(cx, |this, cx| {
                                                this.enqueue_uninstall(&nm, &id, src, window, cx)
                                            });
                                        }),
                                )
                            },
                        ),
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
}

fn filtered_installed(state: &AltairState) -> Vec<&InstalledApp> {
    let needle = state.search_text.trim().to_ascii_lowercase();
    state
        .installed
        .iter()
        .filter(|app| {
            if !needle.is_empty() {
                let hay = format!("{} {} {}", app.name, app.publisher, app.id).to_ascii_lowercase();
                if !hay.contains(&needle) {
                    return false;
                }
            }
            match state.library_filter {
                LibraryFilter::All => true,
                LibraryFilter::Managed => app.source != PackageSourceKind::Unknown,
                LibraryFilter::Unmanaged => app.source == PackageSourceKind::Unknown,
                LibraryFilter::Pinned => app.is_pinned,
                LibraryFilter::Ignored => app.is_ignored,
                LibraryFilter::SelfUpdating => app.is_self_updating,
            }
        })
        .collect()
}
