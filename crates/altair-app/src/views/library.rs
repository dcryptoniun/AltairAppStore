use crate::app::AltairApp;
use crate::components::{
    active_task_pill, animate_pop_in, attach_smooth_scroll, badge_pill, filter_chip_with_hint,
    installed_app_icon_with_cache, loading_banner, selectable_hover_row, sticky_page_viewport,
};
use crate::state::{AltairState, LibraryFilter};
use altair_core::{
    CardDensity, InstallScope, InstalledApp, PackageSourceKind, QueueTask, QueueTaskStatus,
};
use altair_pm::LeftoverSafety;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex, v_virtual_list,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;
use std::rc::Rc;

/// Screen 4: Library (Installed Apps, Adoption, Pinning, and Clean Uninstall Preview).
pub fn render_library(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let state = &app_root.state;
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
                                .child(state.t("library-title")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{}{}",
                                    state.tf(
                                        "library-summary",
                                        &[
                                            (
                                                "shown",
                                                altair_core::FluentValue::from(
                                                    filtered.len() as i64,
                                                ),
                                            ),
                                            (
                                                "total",
                                                altair_core::FluentValue::from(
                                                    state.installed.len() as i64,
                                                ),
                                            ),
                                        ],
                                    ),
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
                                .label(state.t("library-export-bundle"))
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
                                    state.t("library-rescanning")
                                } else {
                                    state.t("library-rescan")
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
                    this.child(animate_pop_in(
                        "lib-sel-bar-anim",
                        state.effective_reduced_motion(),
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
                    ))
                }),
        );

    let cleanup_panel: Option<AnyElement> = state.cleanup_preview.as_ref().map(|(app_name, entries)| {
        let v_close = view.clone();
        let v_clean = view.clone();
        let v_safe = view.clone();
        let v_all = view.clone();
        let v_none = view.clone();
        let total_mb = entries.iter().map(|e| e.size_bytes).sum::<u64>() as f64 / (1024.0 * 1024.0);
        let selected_count = entries.iter().filter(|e| e.can_delete()).count();
        let selected_mb = entries
            .iter()
            .filter(|e| e.can_delete())
            .map(|e| e.size_bytes)
            .sum::<u64>() as f64
            / (1024.0 * 1024.0);
        animate_pop_in(
            "lib-cleanup-panel",
            state.effective_reduced_motion(),
            div()
                    .p_4()
                    .rounded(px(12.0))
                    .bg(cx.theme().secondary)
                    .border_1()
                    .border_color(cx.theme().warning.opacity(0.6))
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
                                                    .child(state.tf(
                                                        "library-cleanup-title",
                                                        &[
                                                            (
                                                                "count",
                                                                altair_core::FluentValue::from(
                                                                    entries.len() as i64,
                                                                ),
                                                            ),
                                                            (
                                                                "app",
                                                                altair_core::FluentValue::from(
                                                                    app_name.as_str(),
                                                                ),
                                                            ),
                                                            (
                                                                "mb",
                                                                altair_core::FluentValue::from(
                                                                    format!("{total_mb:.2}"),
                                                                ),
                                                            ),
                                                        ],
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(
                                                        "Cross-checked against still-installed apps and active processes. Choose what to remove safely:",
                                                    ),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .flex_wrap()
                                            .child(
                                                Button::new("clean-safe-only")
                                                    .ghost()
                                                    .xsmall()
                                                    .label("Safe Only")
                                                    .tooltip("Select only folders classified Safe to Remove")
                                                    .on_click(move |_, _, cx| {
                                                        v_safe.update(cx, |app, cx| {
                                                            app.select_safe_leftovers_only(cx)
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("clean-sel-all")
                                                    .ghost()
                                                    .xsmall()
                                                    .label("Select Removable")
                                                    .on_click(move |_, _, cx| {
                                                        v_all.update(cx, |app, cx| {
                                                            app.select_all_leftovers(true, cx)
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("clean-sel-none")
                                                    .ghost()
                                                    .xsmall()
                                                    .label("Uncheck All")
                                                    .on_click(move |_, _, cx| {
                                                        v_none.update(cx, |app, cx| {
                                                            app.select_all_leftovers(false, cx)
                                                        });
                                                    }),
                                            )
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
                                            .when(selected_count > 0, |b| {
                                                b.child(
                                                    Button::new("clean-confirm")
                                                        .danger()
                                                        .xsmall()
                                                        .icon(IconName::Trash)
                                                        .label(format!(
                                                            "Delete Selected ({selected_count} • {selected_mb:.2} MB)"
                                                        ))
                                                        .on_click(move |_, window, cx| {
                                                            v_clean.update(cx, |app, cx| {
                                                                app.delete_previewed_leftovers(window, cx)
                                                            });
                                                        }),
                                                )
                                            }),
                                    ),
                            )
                            .children(entries.iter().enumerate().map(|(idx, e)| {
                                let size_kb = e.size_bytes as f64 / 1024.0;
                                let prefix = if e.size_incomplete { "at least " } else { "" };
                                let (safety_fg, safety_bg) = match e.safety {
                                    LeftoverSafety::SafeToRemove => {
                                        (cx.theme().success, cx.theme().success.opacity(0.16))
                                    }
                                    LeftoverSafety::SharedCaution => {
                                        (cx.theme().warning, cx.theme().warning.opacity(0.16))
                                    }
                                    LeftoverSafety::NeedsAdmin => {
                                        (cx.theme().primary, cx.theme().primary.opacity(0.16))
                                    }
                                    LeftoverSafety::SkippedInUse => (
                                        cx.theme().danger,
                                        cx.theme().danger.opacity(0.16),
                                    ),
                                };
                                let can_select = e.can_select();
                                let v_chk = view.clone();
                                let open_path = e.path.clone();
                                h_flex()
                                    .id(SharedString::from(format!("clean-row-{idx}")))
                                    .justify_between()
                                    .items_center()
                                    .gap_2p5()
                                    .p_2p5()
                                    .rounded(px(8.0))
                                    .bg(cx.theme().popover)
                                    .border_1()
                                    .border_color(if e.selected {
                                        cx.theme().warning.opacity(0.45)
                                    } else {
                                        cx.theme().border
                                    })
                                    .when(can_select, |row| {
                                        let hover_bg = cx.theme().secondary.opacity(0.6);
                                        let hover_border = cx.theme().primary.opacity(0.48);
                                        row.hover(move |s| {
                                            s.bg(hover_bg).border_color(hover_border)
                                        })
                                    })
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_start()
                                            .flex_1()
                                            .min_w_0()
                                            .when(can_select, |this| {
                                                this.child(
                                                    Button::new(SharedString::from(format!(
                                                        "clean-chk-{idx}"
                                                    )))
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(if e.selected {
                                                        IconName::Check
                                                    } else {
                                                        IconName::Square
                                                    })
                                                    .on_click(move |_, _, cx| {
                                                        v_chk.update(cx, |app, cx| {
                                                            app.toggle_leftover_selection(idx, cx);
                                                        });
                                                    }),
                                                )
                                            })
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        h_flex()
                                                            .gap_1p5()
                                                            .items_center()
                                                            .flex_wrap()
                                                            .child(badge_pill(
                                                                e.safety.label(),
                                                                safety_fg,
                                                                safety_bg,
                                                            ))
                                                            .child(badge_pill(
                                                                &e.root_label,
                                                                cx.theme().muted_foreground,
                                                                cx.theme().secondary,
                                                            ))
                                                            .child(badge_pill(
                                                                e.confidence.label(),
                                                                cx.theme().muted_foreground,
                                                                cx.theme().secondary,
                                                            ))
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_medium()
                                                                    .text_color(cx.theme().foreground)
                                                                    .truncate()
                                                                    .child(format!(
                                                                        "{}",
                                                                        e.path.display()
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(format!(
                                                                "{} ({prefix}{size_kb:.1} KB • {} file(s))",
                                                                e.reason,
                                                                e.file_count
                                                            )),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("clean-open-{idx}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::FolderOpen)
                                            .label("Open")
                                            .tooltip("Inspect this folder in File Explorer")
                                            .on_click(move |_, _, cx| {
                                                cx.open_with_system(&open_path);
                                            }),
                                    )
                            })),
                    ),
            )
    });

    let total_filtered = filtered.len();
    let show_all = state.library_show_all;
    let visible_count = if show_all {
        total_filtered
    } else {
        total_filtered.min(150)
    };
    let has_footer = total_filtered > 150;
    let has_active_queue = state.queue.iter().any(|t| t.status.is_active());
    let has_failed_queue = state
        .queue
        .iter()
        .any(|t| t.status == QueueTaskStatus::Failed);
    let can_elevate = has_failed_queue && !altair_pm::is_running_elevated();
    let base_row_h: f32 = match state.settings.card_density {
        CardDensity::Compact => 62.0,
        CardDensity::Comfortable => 70.0,
        CardDensity::Spacious => 78.0,
    };

    let list_viewport: AnyElement = if total_filtered == 0 {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .p_8()
                    .rounded(px(14.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        v_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(if state.scanning_inventory {
                                        "Scanning installed Windows apps..."
                                    } else {
                                        "No installed apps match the current filter."
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Try switching Library filter chips or clearing the search box."),
                            ),
                    ),
            )
            .into_any_element()
    } else {
        let mut item_sizes: Vec<Size<Pixels>> =
            Vec::with_capacity(visible_count + usize::from(has_footer));
        for app in filtered.iter().take(visible_count) {
            let active = has_active_queue && state.active_task_for_installed(app).is_some();
            let h = if active {
                base_row_h + 20.0
            } else {
                base_row_h
            };
            item_sizes.push(size(px(1.0), px(h)));
        }
        if has_footer {
            item_sizes.push(size(px(1.0), px(54.0)));
        }
        let item_sizes = Rc::new(item_sizes);
        let scroll_handle = app_root.library_scroll_handle.clone();
        let wheel_handle = scroll_handle.base_handle().clone();
        let reduced_motion = state.effective_reduced_motion();
        let unmanaged_tip = state.unmanaged_explanation();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                v_virtual_list(
                    view,
                    "library-vlist",
                    item_sizes,
                    move |app_view, range, window, cx| {
                        let view_ent = cx.entity();
                        let state = &app_view.state;
                        let rows_filtered = filtered_installed(state);
                        let row_total = rows_filtered.len();
                        let row_show_all = state.library_show_all;
                        let row_visible = if row_show_all {
                            row_total
                        } else {
                            row_total.min(150)
                        };
                        let row_has_footer = row_total > 150;
                        let density = state.settings.card_density;
                        let mut rows = Vec::with_capacity(range.len());

                        for row_idx in range {
                            if row_idx < row_visible {
                                let app = rows_filtered[row_idx];
                                let key = app.effective_package_id();
                                let selected = state.selected_library_ids.contains(key);
                                let active_task = if has_active_queue {
                                    state.active_task_for_installed(app)
                                } else {
                                    None
                                };
                                let failed_task_id = if can_elevate {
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
                                let linked_gh = (app.source == PackageSourceKind::Unknown)
                                    .then(|| state.custom_or_catalog_github_repo(app))
                                    .flatten();

                                let row_el = div()
                                    .id(SharedString::from(format!("lib-vrow-{row_idx}")))
                                    .w_full()
                                    .pb_1p5()
                                    .child(render_library_row(
                                        app,
                                        icon_path,
                                        selected,
                                        active_task,
                                        failed_task_id,
                                        is_running,
                                        unmanaged_tip,
                                        linked_gh.as_deref(),
                                        density,
                                        view_ent.clone(),
                                        cx,
                                    ));

                                rows.push(attach_smooth_scroll(
                                    row_el,
                                    "lib-smooth-scroll",
                                    wheel_handle.clone(),
                                    reduced_motion,
                                    window,
                                    cx,
                                ));
                            } else if row_has_footer && row_idx == row_visible {
                                let v_show_more = view_ent.clone();
                                let footer_el = div()
                                    .id("lib-vrow-footer")
                                    .w_full()
                                    .pt_1()
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .px_4()
                                            .py_2p5()
                                            .rounded(px(10.0))
                                            .bg(cx.theme().popover)
                                            .border_1()
                                            .border_color(cx.theme().border)
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(format!(
                                                        "Showing {row_visible} of {row_total} matching installed apps"
                                                    )),
                                            )
                                            .child(
                                                Button::new("lib-toggle-show-all")
                                                    .outline()
                                                    .xsmall()
                                                    .label(if row_show_all {
                                                        state.t("library-collapse")
                                                    } else {
                                                        state.tf(
                                                            "library-show-all",
                                                            &[(
                                                                "count",
                                                                altair_core::FluentValue::from(
                                                                    row_total as i64,
                                                                ),
                                                            )],
                                                        )
                                                    })
                                                    .tooltip("Toggle showing all installed applications beyond the initial 150 rows")
                                                    .on_click(move |_, _, cx| {
                                                        v_show_more.update(cx, |app, cx| {
                                                            app.state.library_show_all =
                                                                !app.state.library_show_all;
                                                            cx.notify();
                                                        });
                                                    }),
                                            ),
                                    );
                                rows.push(attach_smooth_scroll(
                                    footer_el,
                                    "lib-smooth-scroll",
                                    wheel_handle.clone(),
                                    reduced_motion,
                                    window,
                                    cx,
                                ));
                            }
                        }
                        rows
                    },
                )
                .track_scroll(&scroll_handle),
            )
            .vertical_scrollbar(&scroll_handle)
            .into_any_element()
    };

    let body = v_flex()
        .size_full()
        .min_h_0()
        .gap_3()
        .when_some(cleanup_panel, |this, el| {
            this.child(div().flex_shrink_0().w_full().child(el))
        })
        .child(list_viewport);

    sticky_page_viewport(header, body, cx)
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
    unmanaged_tip: &'static str,
    linked_github_repo: Option<&str>,
    density: CardDensity,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let key = app.effective_package_id().to_string();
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
    let key_sel = key.clone();
    let key_upd = key.clone();
    let key_pin = key.clone();
    let key_unign = key.clone();
    let key_uninst = key.clone();
    let name_upd = app.name.clone();
    let name_launch = app.name.clone();
    let name_uninst = app.name.clone();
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

    selectable_hover_row(SharedString::from(format!("lib-row-{key}")), selected, cx)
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
                                    let id_str = app.effective_package_id();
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
                        .child(
                        if app.source == PackageSourceKind::Unknown {
                            if let Some(repo) = linked_github_repo {
                                let repo_tip = SharedString::from(format!(
                                    "Unmanaged app tracked via GitHub Releases ({repo}) — HTTPS API"
                                ));
                                h_flex()
                                    .id(SharedString::from(format!("lib-gh-tip-{key}")))
                                    .child(badge_pill(
                                        "GitHub",
                                        cx.theme().accent,
                                        cx.theme().secondary,
                                    ))
                                    .tooltip(move |window, cx| {
                                        gpui_kit::component::tooltip::Tooltip::new(repo_tip.clone())
                                            .build(window, cx)
                                    })
                                    .into_any_element()
                            } else {
                                let v_track = view.clone();
                                let inst_track = app.clone();
                                h_flex()
                                    .id(SharedString::from(format!("lib-unm-tip-{key}")))
                                    .gap_1()
                                    .items_center()
                                    .child(badge_pill(
                                        app.source.display_name(),
                                        cx.theme().warning,
                                        cx.theme().secondary,
                                    ))
                                    .child(
                                        Button::new(SharedString::from(format!("lib-track-gh-{key}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Github)
                                            .tooltip("Link a GitHub repository to check updates for this unmanaged app")
                                            .on_click(move |_, window, cx| {
                                                let inst = inst_track.clone();
                                                v_track.update(cx, |this, cx| {
                                                    let slug = this.state.register_installed_detail_app(&inst);
                                                    let hint = this
                                                        .state
                                                        .suggested_github_hint_for(&inst)
                                                        .map(str::to_string);
                                                    let pkg = inst.effective_package_id().to_string();
                                                    this.state.detail_tab = crate::state::AppDetailTab::Sources;
                                                    this.sync_detail_github_input(
                                                        &pkg,
                                                        hint.as_deref(),
                                                        window,
                                                        cx,
                                                    );
                                                    this.open_app_detail(&slug, cx);
                                                });
                                            }),
                                    )
                                    .tooltip({
                                        let why = SharedString::from(unmanaged_tip);
                                        move |window, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(why.clone())
                                                .build(window, cx)
                                        }
                                    })
                                    .into_any_element()
                            }
                        } else {
                            badge_pill(
                                app.source.display_name(),
                                cx.theme().primary,
                                cx.theme().secondary,
                            )
                            .into_any_element()
                        },
                    )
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
                        .when(
                            active_task.is_none()
                                && (src != PackageSourceKind::Unknown
                                    || app.uninstall_command.is_some()),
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

fn contains_ascii_icase(haystack: &str, needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    let hay = haystack.as_bytes();
    if hay.len() < needle.len() {
        return false;
    }
    hay.windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

fn filtered_installed(state: &AltairState) -> Vec<&InstalledApp> {
    let trimmed = state.search_text.trim();
    let has_needle = !trimmed.is_empty();
    let needle_bytes = trimmed.as_bytes();
    state
        .installed
        .iter()
        .filter(|app| {
            if has_needle
                && !contains_ascii_icase(&app.name, needle_bytes)
                && !contains_ascii_icase(&app.publisher, needle_bytes)
                && !contains_ascii_icase(&app.id, needle_bytes)
            {
                return false;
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
