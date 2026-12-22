use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, active_task_pill, animate_pop_in,
    attach_smooth_scroll, badge_pill, filter_chip_with_hint, loading_banner, sticky_page,
    sticky_page_viewport,
};
use crate::state::{AltairState, LibraryFilter, SourceScopeFilter};
use altair_core::{CardDensity, InstallScope, InstalledApp, PackageSourceKind, QueueTaskStatus};
use altair_pm::LeftoverSafety;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
    v_virtual_list,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

mod ignore_list;
mod row;
use ignore_list::render_ignore_list_body;
use row::{LibraryRowProps, render_library_row};

/// Screen 4: Library (Installed Apps, Adoption, Pinning, Ignore List, and Clean Uninstall Preview).
pub fn render_library(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let state = &app_root.state;
    let filtered = filtered_installed(state);
    let dup_group_count = state.duplicate_groups.len();
    let exclusion_count = state.suppressed_updates_count();
    let is_ignore_view = state.library_filter == LibraryFilter::Ignored;
    let v_rescan = view.clone();
    let v_export = view.clone();
    let v_export_wg = view.clone();
    let v_export_ps1 = view.clone();

    let header = v_flex()
        .gap_3()
        .w_full()
        .when(state.scanning_inventory, |this| {
            this.child(loading_banner(
                "Scanning WinGet, Scoop, Chocolatey, enabled dev tools, and Windows Registry...",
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
                                .child(if is_ignore_view {
                                    format!(
                                        "{} ignored app(s) • {} skipped version(s) • Managed in Library",
                                        state.settings.ignored_packages.len(),
                                        state.settings.skipped_versions.len(),
                                    )
                                } else {
                                    format!(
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
                                    )
                                }),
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
                                .disabled(state.scanning_inventory)
                                .label(state.t("library-rescan"))
                                .tooltip(
                                    "Rescan Windows Registry, WinGet, Scoop, Chocolatey, and enabled dev tools (F5)",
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
                            &format!("★ Favorites ({})", state.favorite_count()),
                            "Show your starred favorite apps",
                            LibraryFilter::Favorites,
                            state,
                            view.clone(),
                            cx,
                        ))
                        .child(lib_filter_chip(
                            "Managed",
                            "Apps managed by WinGet, Scoop, Chocolatey, GitHub, or enabled global dev tools",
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
                            &if exclusion_count > 0 {
                                format!("Ignore List ({exclusion_count})")
                            } else {
                                "Ignore List".to_string()
                            },
                            "Manage ignored applications and skipped update versions",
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
                        ))
                        .child(lib_filter_chip(
                            &format!("Duplicates ({dup_group_count})"),
                            "Inspect duplicate installs (Setup vs Portable, different versions, folders, or scopes) and safely remove unwanted copies",
                            LibraryFilter::Duplicates,
                            state,
                            view.clone(),
                            cx,
                        ))
                        .when(!is_ignore_view && state.library_filter != LibraryFilter::Duplicates, |this| {
                            this.child(div().w(px(1.0)).h(px(18.0)).bg(cx.theme().border))
                                .children(
                                    [
                                        (
                                            SourceScopeFilter::All,
                                            "All Ecosystems",
                                            "Include both Desktop/Store apps and Global Dev Tools",
                                        ),
                                        (
                                            SourceScopeFilter::Desktop,
                                            "Desktop & Store",
                                            "Show WinGet, Microsoft Store, Scoop, Chocolatey, GitHub, and Registry apps",
                                        ),
                                        (
                                            SourceScopeFilter::DevTools,
                                            "Dev Tools",
                                            "Show global npm, pipx, uv, .NET, Cargo, PSGallery, Bun, pip, and vcpkg tools",
                                        ),
                                    ]
                                    .into_iter()
                                    .map(|(scope_f, lbl, hint)| {
                                        let v_sc = view.clone();
                                        filter_chip_with_hint(
                                            &format!("lib-scope-{scope_f:?}"),
                                            lbl,
                                            state.library_scope_filter == scope_f,
                                            None,
                                            Some(hint),
                                            cx,
                                            move |_, cx| {
                                                v_sc.update(cx, |app, cx| {
                                                    app.state.library_scope_filter = scope_f;
                                                    cx.notify();
                                                });
                                            },
                                        )
                                    }),
                                )
                        }),
                )
                .when(!is_ignore_view && !state.selected_library_ids.is_empty(), |this| {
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
                                    .small()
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
                                    .small()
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
                                    .small()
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
                                    .outline()
                                    .small()
                                    .label("Uninstall Selected")
                                    .tooltip("Queue uninstalls for all selected apps")
                                    .on_click(move |_, window, cx| {
                                        v_buninst.update(cx, |app, cx| {
                                            app.enqueue_selected_uninstalls(window, cx)
                                        });
                                    }),
                            )
                            .child({
                                let v_deep_sel = view.clone();
                                Button::new("lib-sel-deep-uninst")
                                    .danger()
                                    .small()
                                    .icon(IconName::TriangleAlert)
                                    .label(format!("Deep Uninstall ({count})"))
                                    .tooltip("Open pre-uninstall wizard with Restore Point, dry-run, and deep leftover options")
                                    .on_click(move |_, _, cx| {
                                        v_deep_sel.update(cx, |app, cx| {
                                            app.open_deep_uninstall_for_selected(cx)
                                        });
                                    })
                            })
                            .child(
                                Button::new("lib-sel-clear")
                                    .outline()
                                    .small()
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
                                                    .outline()
                                                    .small()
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
                                                    .outline()
                                                    .small()
                                                    .label("Select Removable")
                                                    .on_click(move |_, _, cx| {
                                                        v_all.update(cx, |app, cx| {
                                                            app.select_all_leftovers(true, cx)
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("clean-sel-none")
                                                    .outline()
                                                    .small()
                                                    .label("Uncheck All")
                                                    .on_click(move |_, _, cx| {
                                                        v_none.update(cx, |app, cx| {
                                                            app.select_all_leftovers(false, cx)
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("clean-dismiss")
                                                    .outline()
                                                    .small()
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
                                                        .small()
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

    let reduced_motion = state.effective_reduced_motion();
    let list_viewport: AnyElement = if total_filtered == 0 {
        if state.scanning_inventory && state.installed.is_empty() {
            EmptyState::new(
                "lib-loading-initial",
                IconName::LoaderCircle,
                state.t("loading-initial-title"),
                state.t("loading-initial-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Primary)
            .reduced_motion(reduced_motion)
            .render(cx)
        } else if state.installed.is_empty() {
            let v_scan = view.clone();
            EmptyState::new(
                "lib-empty-installed",
                IconName::PackageOpen,
                state.t("empty-library-title"),
                state.t("empty-library-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Primary)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("lib-empty-scan")
                    .primary()
                    .small()
                    .icon(IconName::RefreshCw)
                    .disabled(state.scanning_inventory)
                    .label(state.t("empty-library-cta"))
                    .on_click(move |_, _, cx| {
                        v_scan.update(cx, |app, cx| {
                            app.refresh_installed_inventory(true, cx);
                        });
                    }),
            )
            .render(cx)
        } else {
            let has_chip_filters = state.library_filter != LibraryFilter::All
                || state.library_scope_filter != SourceScopeFilter::All;
            let has_search = !state.search_text.trim().is_empty();
            let v_reset = view.clone();
            let reset_btn = if has_chip_filters {
                Some(
                    Button::new("lib-empty-reset")
                        .outline()
                        .small()
                        .label(state.t("empty-clear-filters-cta"))
                        .on_click(move |_, _, cx| {
                            v_reset.update(cx, |app, cx| {
                                app.state.library_filter = LibraryFilter::All;
                                app.state.library_scope_filter = SourceScopeFilter::All;
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                )
            } else if has_search {
                Some(
                    Button::new("lib-empty-clear-search")
                        .outline()
                        .small()
                        .label(state.t("empty-clear-search-cta"))
                        .on_click(move |_, window, cx| {
                            v_reset.update(cx, |app, cx| {
                                app.state.search_text.clear();
                                app.search_input
                                    .update(cx, |inp, cx| inp.set_value("", window, cx));
                                app.state.refresh_browse_results();
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                )
            } else {
                None
            };
            EmptyState::new(
                "lib-empty-card",
                IconName::FunnelX,
                state.t("empty-filtered-title"),
                state.t("empty-library-filtered-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Neutral)
            .reduced_motion(reduced_motion)
            .action_opt(reset_btn)
            .render(cx)
        }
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
                    view.clone(),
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
                                let is_fav = state.is_installed_app_favorited(app);
                                let linked_gh = state.custom_or_catalog_github_repo(app);

                                let row_el = div()
                                    .id(SharedString::from(format!("lib-vrow-{row_idx}")))
                                    .w_full()
                                    .pb_1p5()
                                    .child(render_library_row(
                                        LibraryRowProps {
                                            app,
                                            icon_path,
                                            selected,
                                            favorited: is_fav,
                                            active_task,
                                            failed_task_id,
                                            is_running,
                                            unmanaged_tip,
                                            linked_github_repo: linked_gh.as_deref(),
                                            density,
                                            view: view_ent.clone(),
                                        },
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

    if state.library_filter == LibraryFilter::Ignored {
        let ignore_body = render_ignore_list_body(state, view, cx);
        return sticky_page(
            "lib-ign-scroll",
            state.effective_reduced_motion(),
            header,
            ignore_body,
            cx,
        );
    }

    if state.library_filter == LibraryFilter::Duplicates {
        let dup_body = render_duplicates_body(state, view, cleanup_panel, cx);
        return sticky_page(
            "lib-dup-scroll",
            state.effective_reduced_motion(),
            header,
            dup_body,
            cx,
        );
    }

    let dup_banner: Option<AnyElement> = if state.library_filter == LibraryFilter::Favorites {
        let missing_favs: Vec<altair_core::FavoriteAppEntry> =
            state.uninstalled_favorites().into_iter().cloned().collect();
        let show_missing = state.library_show_uninstalled_favorites;
        if missing_favs.is_empty() {
            None
        } else {
            let v_tog = view.clone();
            let v_inst_all = view.clone();
            let missing_n = missing_favs.len();
            Some(
                v_flex()
                    .gap_2()
                    .p_3()
                    .rounded(px(10.0))
                    .bg(cx.theme().warning.opacity(0.08))
                    .border_1()
                    .border_color(cx.theme().warning.opacity(0.32))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(format!(
                                        "{missing_n} favorited app(s) are not installed on this PC"
                                    )),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        Button::new("lib-fav-install-missing")
                                            .primary()
                                            .xsmall()
                                            .icon(IconName::Download)
                                            .label(format!("Install Missing ({missing_n})"))
                                            .on_click(move |_, window, cx| {
                                                v_inst_all.update(cx, |app, cx| {
                                                    app.install_missing_favorites(window, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("lib-fav-toggle-missing")
                                            .outline()
                                            .xsmall()
                                            .label(if show_missing { "Hide" } else { "Show" })
                                            .on_click(move |_, _, cx| {
                                                v_tog.update(cx, |app, cx| {
                                                    app.state.library_show_uninstalled_favorites =
                                                        !app.state
                                                            .library_show_uninstalled_favorites;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .when(show_missing, |box_el| {
                        box_el.child(h_flex().gap_2().flex_wrap().children(
                            missing_favs.into_iter().map(|fav| {
                                let v_one = view.clone();
                                let nm = fav.display_name.clone();
                                let slug = fav.catalog_slug.clone();
                                let src = fav.preferred_source;
                                let pkg = fav.package_id.clone();
                                let can_inst = src.is_some()
                                    && src != Some(PackageSourceKind::Unknown)
                                    && pkg.is_some();
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .px_2p5()
                                    .py_1()
                                    .rounded(px(8.0))
                                    .bg(cx.theme().popover)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(cx.theme().foreground)
                                            .child(fav.display_name),
                                    )
                                    .when(can_inst, |chip| {
                                        chip.child(
                                            Button::new(SharedString::from(format!(
                                                "lib-fav-one-{}",
                                                fav.canonical_key
                                            )))
                                            .outline()
                                            .xsmall()
                                            .label("Install")
                                            .on_click(move |_, window, cx| {
                                                if let (Some(s), Some(p)) = (src, pkg.clone()) {
                                                    let sl = slug.clone();
                                                    let name = nm.clone();
                                                    v_one.update(cx, |app, cx| {
                                                        app.enqueue_package_op(
                                                            sl,
                                                            p,
                                                            name,
                                                            s,
                                                            altair_core::QueueTaskKind::Install,
                                                            false,
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                }
                                            }),
                                        )
                                    })
                            }),
                        ))
                    })
                    .into_any_element(),
            )
        }
    } else if state.library_filter == LibraryFilter::All && dup_group_count > 0 {
        let v_go_dups = view.clone();
        Some(
                div()
                    .px_4()
                    .py_2p5()
                    .rounded(px(10.0))
                    .bg(cx.theme().warning.opacity(0.10))
                    .border_1()
                    .border_color(cx.theme().warning.opacity(0.45))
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
                                    .child(badge_pill(
                                        &format!("{dup_group_count} Duplicate(s)"),
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.18),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child("Duplicate app copies detected (different versions, Setup vs Portable, or User vs All-Users scopes). Review before cleaning up."),
                                    ),
                            )
                            .child(
                                Button::new("lib-open-dups")
                                    .outline()
                                    .small()
                                    .icon(IconName::Layers)
                                    .label("Review Duplicates")
                                    .tooltip("Inspect duplicate installations and keep only the copy you want")
                                    .on_click(move |_, _, cx| {
                                        v_go_dups.update(cx, |app, cx| {
                                            app.state.library_filter = LibraryFilter::Duplicates;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    .into_any_element(),
            )
    } else {
        None
    };

    let deep_cleanup_panel = render_deep_cleanup_panel(state, view.clone(), cx);
    let orphans_panel = render_program_files_orphans_panel(state, view.clone(), cx);

    let body = v_flex()
        .size_full()
        .min_h_0()
        .gap_3()
        .when_some(deep_cleanup_panel, |this, el| {
            this.child(div().flex_shrink_0().w_full().child(el))
        })
        .when_some(orphans_panel, |this, el| {
            this.child(div().flex_shrink_0().w_full().child(el))
        })
        .when_some(cleanup_panel, |this, el| {
            this.child(div().flex_shrink_0().w_full().child(el))
        })
        .when_some(dup_banner, |this, el| {
            this.child(div().flex_shrink_0().w_full().child(el))
        })
        .child(list_viewport);

    sticky_page_viewport(header, body, cx)
}

fn render_deep_cleanup_panel(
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

fn render_program_files_orphans_panel(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Option<AnyElement> {
    if !state.program_files_orphans_open {
        return None;
    }
    let v_close = view.clone();
    let v_rescan = view;
    Some(
        div()
            .p_4()
            .rounded(px(12.0))
            .bg(cx.theme().secondary)
            .border_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(if state.scanning_program_orphans {
                                        "Scanning Program Files for orphaned folders...".to_string()
                                    } else {
                                        format!(
                                            "Program Files Orphan Audit ({} found)",
                                            state.program_files_orphans.len()
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(
                                        Button::new("pf-orph-rescan")
                                            .outline()
                                            .small()
                                            .icon(IconName::RefreshCw)
                                            .label("Rescan")
                                            .on_click(move |_, _, cx| {
                                                v_rescan.update(cx, |app, cx| {
                                                    app.scan_program_files_orphans_now(cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("pf-orph-close")
                                            .ghost()
                                            .small()
                                            .icon(IconName::X)
                                            .on_click(move |_, _, cx| {
                                                v_close.update(cx, |app, cx| {
                                                    app.state.program_files_orphans_open = false;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .children(state.program_files_orphans.iter().take(25).enumerate().map(
                        |(idx, orphan)| {
                            let path = orphan.path.clone();
                            let tip = SharedString::from(orphan.confidence.summary_tooltip());
                            h_flex()
                                .justify_between()
                                .items_center()
                                .p_2()
                                .rounded(px(8.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            h_flex()
                                                .id(SharedString::from(format!("pf-why-{idx}")))
                                                .child(badge_pill(
                                                    orphan.confidence.tier.label(),
                                                    cx.theme().muted_foreground,
                                                    cx.theme().secondary,
                                                ))
                                                .tooltip(move |window, cx| {
                                                    Tooltip::new(tip.clone()).build(window, cx)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(orphan.path.display().to_string()),
                                        ),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("pf-open-{idx}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::FolderOpen)
                                        .on_click(move |_, _, cx| {
                                            cx.open_with_system(&path);
                                        }),
                                )
                        },
                    )),
            )
            .into_any_element(),
    )
}

fn render_duplicates_body(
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
    let dup_indices: Option<std::collections::HashSet<usize>> =
        (state.library_filter == LibraryFilter::Duplicates).then(|| {
            state
                .duplicate_groups
                .iter()
                .flat_map(|g| g.member_indices.iter().copied())
                .collect()
        });
    state
        .installed
        .iter()
        .enumerate()
        .filter(|(idx, app)| {
            if has_needle
                && !contains_ascii_icase(&app.name, needle_bytes)
                && !contains_ascii_icase(&app.publisher, needle_bytes)
                && !contains_ascii_icase(&app.id, needle_bytes)
            {
                return false;
            }
            if !state.library_scope_filter.matches(app.source) {
                return false;
            }
            match state.library_filter {
                LibraryFilter::All => true,
                LibraryFilter::Favorites => state.is_installed_app_favorited(app),
                LibraryFilter::Managed => app.source != PackageSourceKind::Unknown,
                LibraryFilter::Unmanaged => app.source == PackageSourceKind::Unknown,
                LibraryFilter::Pinned => app.is_pinned,
                LibraryFilter::Ignored => app.is_ignored,
                LibraryFilter::SelfUpdating => app.is_self_updating,
                LibraryFilter::Duplicates => dup_indices.as_ref().is_some_and(|s| s.contains(idx)),
            }
        })
        .map(|(_, app)| app)
        .collect()
}
