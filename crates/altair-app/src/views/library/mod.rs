use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, animate_pop_in, attach_smooth_scroll,
    badge_pill, filter_chip_with_hint, kpi_stat_card, loading_banner, segmented_bar,
    skeleton_row_list, sticky_page, sticky_page_viewport, table_col_header, table_header_row,
    table_shell,
};
use crate::state::{AltairState, LibraryFilter, LibrarySort, Screen, SourceScopeFilter};
use altair_core::{
    CardDensity, FootprintSummary, InstalledApp, PackageSourceKind, QueueTaskStatus, format_bytes,
};
use altair_pm::LeftoverSafety;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
    v_virtual_list,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

mod deep_cleanup;
mod duplicates;
mod external_releases;
mod folders;
mod footprint_drawer;
mod ignore_list;
mod orphans;
mod row;
use deep_cleanup::render_deep_cleanup_panel;
use duplicates::render_duplicates_body;
use external_releases::render_external_releases_panel;
use folders::render_library_folders_panel;
use footprint_drawer::render_footprint_drawer;
use ignore_list::render_ignore_list_body;
use orphans::render_program_files_orphans_panel;
use row::{
    LIB_COL_ACTION, LIB_COL_CHK, LIB_COL_ECO, LIB_COL_SIZE, LIB_COL_TAGS, LibraryRowProps,
    render_library_row,
};
use std::collections::BTreeMap;

pub fn render_library(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let state = &app_root.state;
    let filtered = filtered_installed(state);
    let dup_group_count = state.duplicate_groups.len();
    let exclusion_count = state.suppressed_updates_count();
    let is_ignore_view = state.library_filter == LibraryFilter::Ignored;
    let mut fp_summary = FootprintSummary::default();
    let mut per_drive_bytes: BTreeMap<String, u64> = BTreeMap::new();
    for app in &state.installed {
        fp_summary.app_count += 1;
        let key = app.effective_package_id().to_ascii_lowercase();
        let app_bytes = if let Some(fp) = state.footprint_cache.get(&key) {
            fp_summary.scanned_count += 1;
            fp_summary.total_bytes = fp_summary.total_bytes.saturating_add(fp.total_bytes());
            fp_summary.cache_bytes = fp_summary.cache_bytes.saturating_add(fp.cache_bytes);
            if fp.has_large_cache() {
                fp_summary.large_cache_count += 1;
            }
            fp.total_bytes()
        } else if let Some(kb) = app.estimated_size_kb {
            let b = kb.saturating_mul(1024);
            fp_summary.total_bytes = fp_summary.total_bytes.saturating_add(b);
            b
        } else {
            0
        };
        if app_bytes > 0
            && let Some(drv) = app.drive_letter()
        {
            *per_drive_bytes.entry(drv).or_default() += app_bytes;
        }
    }
    let updates_ready_count = state.actionable_updates_count();
    let mut available_drives: Vec<String> = state
        .installed
        .iter()
        .filter_map(InstalledApp::drive_letter)
        .collect();
    available_drives.sort();
    available_drives.dedup();
    let mut drive_sizes_sorted: Vec<(String, u64)> = per_drive_bytes.into_iter().collect();
    drive_sizes_sorted.sort_by_key(|a| std::cmp::Reverse(a.1));

    let v_rescan = view.clone();
    let v_export = view.clone();
    let v_export_wg = view.clone();
    let v_export_ps1 = view.clone();
    let v_upd_all_kpi = view.clone();
    let v_clean_kpi = view.clone();
    let v_fp_rescan_tb = view.clone();
    let v_open_cleaner_tb = view.clone();

    let kpi_strip = {
        let drive_palette = [
            cx.theme().warning,
            cx.theme().accent,
            cx.theme().success,
            cx.theme().primary,
        ];
        let drive_segs: Vec<(f32, Hsla)> = drive_sizes_sorted
            .iter()
            .take(4)
            .enumerate()
            .map(|(i, (_, b))| (*b as f32, drive_palette[i % drive_palette.len()]))
            .collect();
        let drive_text = if drive_sizes_sorted.is_empty() {
            "No disk data yet".to_string()
        } else {
            drive_sizes_sorted
                .iter()
                .take(3)
                .map(|(d, b)| format!("{d} {}", format_bytes(*b)))
                .collect::<Vec<_>>()
                .join("  •  ")
        };
        let total_size_sub = format!("{} total space", format_bytes(fp_summary.total_bytes));
        let updates_sub = if updates_ready_count == 0 {
            "All apps up to date".to_string()
        } else {
            "Ready to install".to_string()
        };
        let cache_sub = if fp_summary.large_cache_count > 0 {
            let w = if fp_summary.large_cache_count == 1 {
                "app"
            } else {
                "apps"
            };
            format!("{} large cache {w}", fp_summary.large_cache_count)
        } else {
            format!(
                "{} / {} scanned",
                fp_summary.scanned_count, fp_summary.app_count
            )
        };
        h_flex()
            .w_full()
            .gap_3()
            .flex_wrap()
            .child(kpi_stat_card(
                "Total Installed",
                &if fp_summary.app_count == 1 {
                    "1 App".to_string()
                } else {
                    format!("{} Apps", fp_summary.app_count)
                },
                Some(&total_size_sub),
                None,
                None,
                None,
                cx,
            ))
            .child(kpi_stat_card(
                "Updates Available",
                &if updates_ready_count == 1 {
                    "1 Update".to_string()
                } else {
                    format!("{updates_ready_count} Updates")
                },
                Some(&updates_sub),
                (updates_ready_count > 0).then_some(cx.theme().warning),
                (updates_ready_count > 0).then(|| {
                    Button::new("lib-kpi-upd-all")
                        .outline()
                        .xsmall()
                        .label("Update All")
                        .tooltip("Open Updates & review all pending updates")
                        .on_click(move |_, _, cx| {
                            v_upd_all_kpi.update(cx, |app, cx| {
                                app.navigate(Screen::Updates, cx);
                            });
                        })
                        .into_any_element()
                }),
                None,
                cx,
            ))
            .child(kpi_stat_card(
                "Cleanable Cache",
                &format_bytes(fp_summary.cache_bytes),
                Some(&cache_sub),
                None,
                Some(
                    Button::new("lib-kpi-clean")
                        .outline()
                        .xsmall()
                        .label("Clean Cache")
                        .tooltip("Open Storage Cleaner to review & reclaim cache safely")
                        .on_click(move |_, _, cx| {
                            v_clean_kpi.update(cx, |app, cx| {
                                app.navigate(Screen::Cleaner, cx);
                            });
                        })
                        .into_any_element(),
                ),
                None,
                cx,
            ))
            .child(kpi_stat_card(
                "Storage Drives",
                &drive_text,
                None,
                None,
                None,
                Some(segmented_bar(&drive_segs, 6.0, cx).into_any_element()),
                cx,
            ))
    };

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
                                        "{} ignored {} • {} skipped {} • Managed in Library",
                                        state.settings.ignored_packages.len(),
                                        if state.settings.ignored_packages.len() == 1 {
                                            "app"
                                        } else {
                                            "apps"
                                        },
                                        state.settings.skipped_versions.len(),
                                        if state.settings.skipped_versions.len() == 1 {
                                            "version"
                                        } else {
                                            "versions"
                                        },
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
                            Button::new("lib-rescan")
                                .primary()
                                .small()
                                .icon(IconName::RefreshCw)
                                .disabled(state.scanning_inventory)
                                .label(state.t("library-rescan"))
                                .tooltip(
                                    "Rescan Windows Registry, WinGet, Scoop, Chocolatey, enabled drives, custom folders, and dev tools (F5)",
                                )
                                .on_click(move |_, _, cx| {
                                    v_rescan.update(cx, |app, cx| {
                                        app.refresh_installed_inventory(true, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("lib-export-menu")
                                .outline()
                                .small()
                                .icon(IconName::Download)
                                .label("Export  ▾")
                                .tooltip("Export installed apps as .toml bundle, WinGet JSON, or PowerShell script")
                                .dropdown_menu(move |menu, _, _| {
                                    let v1 = v_export.clone();
                                    let v2 = v_export_wg.clone();
                                    let v3 = v_export_ps1.clone();
                                    menu.item(
                                        PopupMenuItem::new("Export .toml Bundle")
                                            .icon(IconName::Package)
                                            .on_click(move |_, window, cx| {
                                                v1.update(cx, |app, cx| {
                                                    app.export_pc_bundle(false, window, cx)
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("WinGet JSON")
                                            .icon(IconName::FileCode)
                                            .on_click(move |_, window, cx| {
                                                v2.update(cx, |app, cx| {
                                                    app.export_winget_json(false, window, cx)
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("PowerShell .ps1 Script")
                                            .icon(IconName::Terminal)
                                            .on_click(move |_, window, cx| {
                                                v3.update(cx, |app, cx| {
                                                    app.export_powershell_script(false, window, cx)
                                                });
                                            }),
                                    )
                                }),
                        )
                        .child({
                            let v_fld = view.clone();
                            let open = state.library_folders_panel_open;
                            Button::new("lib-folders-btn")
                                .outline()
                                .small()
                                .icon(IconName::FolderOpen)
                                .label(if open {
                                    "Hide Folders"
                                } else {
                                    "Folders & Drives"
                                })
                                .tooltip("Manage multi-drive scanning, add custom scan folders, or pin a standalone portable app folder")
                                .on_click(move |_, _, cx| {
                                    v_fld.update(cx, |app, cx| {
                                        app.state.library_folders_panel_open =
                                            !app.state.library_folders_panel_open;
                                        cx.notify();
                                    });
                                })
                        })
                        .child({
                            let v_ext = view.clone();
                            let open = state.library_external_panel_open;
                            let upd_count = state
                                .settings
                                .tracked_external_apps
                                .iter()
                                .filter(|e| e.has_update())
                                .count();
                            let total = state.settings.tracked_external_apps.len();
                            let lbl = if open {
                                "Hide External".to_string()
                            } else if upd_count > 0 {
                                format!("External Sources ({upd_count}↑)")
                            } else if total > 0 {
                                format!("External Sources ({total})")
                            } else {
                                "External Sources".to_string()
                            };
                            Button::new("lib-external-btn")
                                .outline()
                                .small()
                                .icon(IconName::Globe)
                                .label(lbl)
                                .tooltip("Track & update releases from GitLab, Gitea / Codeberg, itch.io, and Dolphin Emulator")
                                .on_click(move |_, _, cx| {
                                    v_ext.update(cx, |app, cx| {
                                        app.state.library_external_panel_open =
                                            !app.state.library_external_panel_open;
                                        cx.notify();
                                    });
                                })
                        }),
                ),
        )
        // 4-card KPI Summary Strip
        .when(!is_ignore_view, |this| this.child(kpi_strip))
        // Filter Tabs Row
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .items_center()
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
                    "Version Pinned",
                    "Apps whose current version is held so automatic updates are skipped",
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
                .child(lib_filter_chip(
                    &if fp_summary.large_cache_count > 0 {
                        format!(
                            "{} ({})",
                            state.t("footprint-filter-large-cache"),
                            fp_summary.large_cache_count
                        )
                    } else {
                        state.t("footprint-filter-large-cache")
                    },
                    "Show apps whose rebuildable cache exceeds 250 MB or 30% of total footprint",
                    LibraryFilter::LargeCache,
                    state,
                    view.clone(),
                    cx,
                )),
        )
        // Unified Single-Line Toolbar (Drives, Sources, Sort, Rescan Sizes, Open Cleaner, Bulk Actions)
        .when(
            !is_ignore_view && state.library_filter != LibraryFilter::Duplicates,
            |this| {
                let current_drive_lbl = state
                    .library_drive_filter
                    .clone()
                    .unwrap_or_else(|| "All Drives".to_string());
                let current_drive = state.library_drive_filter.clone();
                let drives_for_menu = available_drives.clone();
                let v_drv_menu = view.clone();

                let scope_options = [
                    (SourceScopeFilter::All, "All Sources"),
                    (SourceScopeFilter::Desktop, "Desktop & Store"),
                    (SourceScopeFilter::DevTools, "Dev Tools"),
                ];
                let current_scope_lbl = scope_options
                    .iter()
                    .find(|(m, _)| *m == state.library_scope_filter)
                    .map(|(_, l)| *l)
                    .unwrap_or("All Sources");
                let current_scope = state.library_scope_filter;
                let v_scope_menu = view.clone();

                let sort_options = [
                    (LibrarySort::NameAsc, state.t("footprint-sort-name")),
                    (LibrarySort::SizeDesc, state.t("footprint-sort-size-desc")),
                    (LibrarySort::SizeAsc, state.t("footprint-sort-size-asc")),
                    (LibrarySort::CacheDesc, state.t("footprint-sort-cache-desc")),
                ];
                let current_sort_lbl = sort_options
                    .iter()
                    .find(|(mode, _)| *mode == state.library_sort)
                    .map(|(_, lbl)| lbl.clone())
                    .unwrap_or_else(|| state.t("footprint-sort-name"));
                let current_sort = state.library_sort;
                let v_sort_menu = view.clone();

                let sel_count = state.selected_library_ids.len();
                let v_bupd = view.clone();
                let v_bexp = view.clone();
                let v_bexp_wg = view.clone();
                let v_bexp_ps1 = view.clone();
                let v_bign = view.clone();
                let v_buninst = view.clone();
                let v_deep_sel = view.clone();
                let v_clr = view.clone();

                this.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .items_center()
                                .when(available_drives.len() > 1, |row| {
                                    row.child(
                                        Button::new("lib-drive-dropdown")
                                            .outline()
                                            .small()
                                            .icon(IconName::HardDrive)
                                            .label(format!("{current_drive_lbl}  ▾"))
                                            .tooltip("Filter Library apps by drive")
                                            .dropdown_menu(move |menu, _, _| {
                                                let v_all = v_drv_menu.clone();
                                                let mut m = menu.item(
                                                    PopupMenuItem::new("All Drives")
                                                        .checked(current_drive.is_none())
                                                        .on_click(move |_, _, cx| {
                                                            v_all.update(cx, |app, cx| {
                                                                app.state.library_drive_filter =
                                                                    None;
                                                                cx.notify();
                                                            });
                                                        }),
                                                );
                                                for drv in &drives_for_menu {
                                                    let d = drv.clone();
                                                    let checked = current_drive
                                                        .as_deref()
                                                        .is_some_and(|c| c.eq_ignore_ascii_case(&d));
                                                    let v_pick = v_drv_menu.clone();
                                                    m = m.item(
                                                        PopupMenuItem::new(d.clone())
                                                            .checked(checked)
                                                            .on_click(move |_, _, cx| {
                                                                let dd = d.clone();
                                                                v_pick.update(cx, |app, cx| {
                                                                    app.state.library_drive_filter =
                                                                        Some(dd);
                                                                    cx.notify();
                                                                });
                                                            }),
                                                    );
                                                }
                                                m
                                            }),
                                    )
                                })
                                .child(
                                    Button::new("lib-scope-dropdown")
                                        .outline()
                                        .small()
                                        .label(format!("{current_scope_lbl}  ▾"))
                                        .tooltip("Filter by source (Desktop & Store vs global Dev Tools)")
                                        .dropdown_menu(move |menu, _, _| {
                                            let mut m = menu;
                                            for (mode, lbl) in scope_options {
                                                let v_pick = v_scope_menu.clone();
                                                m = m.item(
                                                    PopupMenuItem::new(lbl)
                                                        .checked(current_scope == mode)
                                                        .on_click(move |_, _, cx| {
                                                            v_pick.update(cx, |app, cx| {
                                                                app.state.library_scope_filter =
                                                                    mode;
                                                                cx.notify();
                                                            });
                                                        }),
                                                );
                                            }
                                            m
                                        }),
                                )
                                .child(
                                    Button::new("lib-sort-dropdown")
                                        .outline()
                                        .small()
                                        .icon(IconName::ArrowUpDown)
                                        .label(format!("Sort: {current_sort_lbl}  ▾"))
                                        .tooltip("Sort Library apps")
                                        .dropdown_menu(move |menu, _, _| {
                                            let mut m = menu;
                                            for (sort_mode, lbl) in &sort_options {
                                                let mode = *sort_mode;
                                                let v_pick = v_sort_menu.clone();
                                                m = m.item(
                                                    PopupMenuItem::new(lbl.clone())
                                                        .checked(current_sort == mode)
                                                        .on_click(move |_, _, cx| {
                                                            v_pick.update(cx, |app, cx| {
                                                                app.state.library_sort = mode;
                                                                cx.notify();
                                                            });
                                                        }),
                                                );
                                            }
                                            m
                                        }),
                                )
                                .when(state.footprint_scanning, |row| {
                                    let (done, total) = state.footprint_progress;
                                    row.child(badge_pill(
                                        &state.tf(
                                            "footprint-scanning-progress",
                                            &[
                                                (
                                                    "done",
                                                    altair_core::FluentValue::from(done as i64),
                                                ),
                                                (
                                                    "total",
                                                    altair_core::FluentValue::from(total as i64),
                                                ),
                                            ],
                                        ),
                                        cx.theme().primary,
                                        cx.theme().primary.opacity(0.14),
                                    ))
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(
                                    Button::new("lib-fp-rescan")
                                        .outline()
                                        .small()
                                        .disabled(state.footprint_scanning)
                                        .icon(IconName::RefreshCw)
                                        .label(state.t("footprint-rescan-all"))
                                        .tooltip("Force a full background rescan of every installed app's 3-bucket disk footprint")
                                        .on_click(move |_, _, cx| {
                                            v_fp_rescan_tb.update(cx, |app, cx| {
                                                let keys: Vec<String> = app
                                                    .state
                                                    .installed
                                                    .iter()
                                                    .take(40)
                                                    .map(|a| a.effective_package_id().to_string())
                                                    .collect();
                                                app.start_footprint_scan(true, keys, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("lib-fp-open-cleaner")
                                        .outline()
                                        .small()
                                        .icon(IconName::Trash)
                                        .label(state.t("footprint-open-cleaner"))
                                        .on_click(move |_, _, cx| {
                                            v_open_cleaner_tb.update(cx, |app, cx| {
                                                app.navigate(Screen::Cleaner, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("lib-bulk-actions")
                                        .when(sel_count > 0, |b| b.primary())
                                        .when(sel_count == 0, |b| b.outline())
                                        .small()
                                        .disabled(sel_count == 0)
                                        .label(format!("Bulk Actions ({sel_count})  ▾"))
                                        .tooltip("Run batch actions on checked Library apps")
                                        .dropdown_menu(move |menu, _, _| {
                                            let v1 = v_bupd.clone();
                                            let v2 = v_bexp.clone();
                                            let v3 = v_bexp_wg.clone();
                                            let v4 = v_bexp_ps1.clone();
                                            let v5 = v_bign.clone();
                                            let v6 = v_buninst.clone();
                                            let v7 = v_deep_sel.clone();
                                            let v8 = v_clr.clone();
                                            menu.min_w(px(210.0))
                                                .item(
                                                    PopupMenuItem::new("Update Selected")
                                                        .icon(IconName::ArrowUp)
                                                        .on_click(move |_, window, cx| {
                                                            v1.update(cx, |app, cx| {
                                                                app.enqueue_selected_updates(
                                                                    window, cx,
                                                                )
                                                            });
                                                        }),
                                                )
                                                .separator()
                                                .item(
                                                    PopupMenuItem::new("Export Selected (.toml)")
                                                        .icon(IconName::Package)
                                                        .on_click(move |_, window, cx| {
                                                            v2.update(cx, |app, cx| {
                                                                app.export_pc_bundle(
                                                                    true, window, cx,
                                                                )
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("Export WinGet JSON")
                                                        .icon(IconName::FileCode)
                                                        .on_click(move |_, window, cx| {
                                                            v3.update(cx, |app, cx| {
                                                                app.export_winget_json(
                                                                    true, window, cx,
                                                                )
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("Export .ps1 Script")
                                                        .icon(IconName::Terminal)
                                                        .on_click(move |_, window, cx| {
                                                            v4.update(cx, |app, cx| {
                                                                app.export_powershell_script(
                                                                    true, window, cx,
                                                                )
                                                            });
                                                        }),
                                                )
                                                .separator()
                                                .item(
                                                    PopupMenuItem::new("Ignore Selected")
                                                        .icon(IconName::EyeOff)
                                                        .on_click(move |_, _, cx| {
                                                            v5.update(cx, |app, cx| {
                                                                app.ignore_selected_library(cx)
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("Uninstall Selected")
                                                        .icon(IconName::Trash)
                                                        .on_click(move |_, window, cx| {
                                                            v6.update(cx, |app, cx| {
                                                                app.enqueue_selected_uninstalls(
                                                                    window, cx,
                                                                )
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new(format!(
                                                        "Deep Uninstall ({sel_count})"
                                                    ))
                                                    .icon(IconName::TriangleAlert)
                                                    .on_click(move |_, _, cx| {
                                                        v7.update(cx, |app, cx| {
                                                            app.open_deep_uninstall_for_selected(cx)
                                                        });
                                                    }),
                                                )
                                                .separator()
                                                .item(
                                                    PopupMenuItem::new("Clear Selection")
                                                        .icon(IconName::X)
                                                        .on_click(move |_, _, cx| {
                                                            v8.update(cx, |app, cx| {
                                                                app.state
                                                                    .selected_library_ids
                                                                    .clear();
                                                                cx.notify();
                                                            });
                                                        }),
                                                )
                                        }),
                                ),
                        ),
                )
            },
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
        CardDensity::Compact => 48.0,
        CardDensity::Comfortable => 56.0,
        CardDensity::Spacious => 64.0,
    };

    let reduced_motion = state.effective_reduced_motion();
    let list_viewport: AnyElement = if total_filtered == 0 {
        if state.scanning_inventory && state.installed.is_empty() {
            skeleton_row_list("lib-skel", 7, base_row_h, reduced_motion, cx).into_any_element()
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
                                app.state.library_drive_filter = None;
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

        let all_visible_keys: Vec<String> = filtered
            .iter()
            .take(visible_count)
            .map(|a| a.effective_package_id().to_string())
            .collect();
        let all_selected = !all_visible_keys.is_empty()
            && all_visible_keys
                .iter()
                .all(|k| state.selected_library_ids.contains(k));
        let v_sel_all_hdr = view.clone();
        let v_sort_name_hdr = view.clone();
        let v_sort_size_hdr = view.clone();
        let sort_name_lbl = if state.library_sort == LibrarySort::NameAsc {
            "App Name & Developer  ↑"
        } else {
            "App Name & Developer"
        };
        let sort_size_lbl = match state.library_sort {
            LibrarySort::SizeDesc => "Size  ↓",
            LibrarySort::SizeAsc => "Size  ↑",
            LibrarySort::CacheDesc => "Size (Cache ↓)",
            _ => "Size",
        };
        let table_hdr = table_header_row(cx)
            .flex_shrink_0()
            .child(
                h_flex()
                    .w(px(LIB_COL_CHK))
                    .flex_shrink_0()
                    .justify_center()
                    .child(
                        Button::new("lib-hdr-sel-all")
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
                                "Select all visible apps"
                            })
                            .on_click(move |_, _, cx| {
                                let keys = all_visible_keys.clone();
                                v_sel_all_hdr.update(cx, |app, cx| {
                                    if all_selected {
                                        app.state.selected_library_ids.clear();
                                    } else {
                                        for k in keys {
                                            app.state.selected_library_ids.insert(k);
                                        }
                                    }
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .id("lib-hdr-sort-name")
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .hover(|s| s.text_color(cx.theme().foreground))
                    .on_click(move |_, _, cx| {
                        v_sort_name_hdr.update(cx, |app, cx| {
                            app.state.library_sort = LibrarySort::NameAsc;
                            cx.notify();
                        });
                    })
                    .child(table_col_header(sort_name_lbl, None, false)),
            )
            .child(table_col_header("Type / Tags", Some(LIB_COL_TAGS), false))
            .child(
                div()
                    .id("lib-hdr-sort-size")
                    .w(px(LIB_COL_SIZE))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .hover(|s| s.text_color(cx.theme().foreground))
                    .on_click(move |_, _, cx| {
                        v_sort_size_hdr.update(cx, |app, cx| {
                            app.state.library_sort = match app.state.library_sort {
                                LibrarySort::SizeDesc => LibrarySort::SizeAsc,
                                LibrarySort::SizeAsc => LibrarySort::CacheDesc,
                                _ => LibrarySort::SizeDesc,
                            };
                            cx.notify();
                        });
                    })
                    .child(table_col_header(sort_size_lbl, Some(LIB_COL_SIZE), true)),
            )
            .child(table_col_header("Source", Some(LIB_COL_ECO), false))
            .child(table_col_header("Action", Some(LIB_COL_ACTION), true));

        table_shell(cx)
            .flex_1()
            .min_h_0()
            .child(table_hdr)
            .child(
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
                                let is_pinned_custom = state.settings.custom_apps.iter().any(|c| {
                                    c.id.eq_ignore_ascii_case(&app.id)
                                        || app.install_location.as_deref().is_some_and(|loc| {
                                            c.install_location
                                                .trim()
                                                .trim_end_matches(['\\', '/'])
                                                .eq_ignore_ascii_case(
                                                    loc.trim().trim_end_matches(['\\', '/']),
                                                )
                                        })
                                });
                                let is_location_locked = state
                                    .settings
                                    .package_options_for(key)
                                    .or_else(|| {
                                        app.catalog_slug
                                            .as_deref()
                                            .and_then(|s| state.settings.package_options_for(s))
                                    })
                                    .is_some_and(|o| o.lock_location);

                                let row_el = div()
                                    .id(SharedString::from(format!("lib-vrow-{row_idx}")))
                                    .w_full()
                                    .child(render_library_row(
                                        LibraryRowProps {
                                            app,
                                            icon_path,
                                            selected,
                                            is_odd: row_idx % 2 == 1,
                                            favorited: is_fav,
                                            active_task,
                                            failed_task_id,
                                            is_running,
                                            unmanaged_tip,
                                            linked_github_repo: linked_gh.as_deref(),
                                            is_pinned_custom,
                                            is_location_locked,
                                            footprint: state
                                                .footprint_cache
                                                .get(&key.to_ascii_lowercase()),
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
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .px_4()
                                            .py_2p5()
                                            .bg(cx.theme().secondary.opacity(0.42))
                                            .border_t_1()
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
            .vertical_scrollbar(&scroll_handle),
        )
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
                                        "{} not installed on this PC",
                                        crate::components::pluralize(
                                            missing_n,
                                            "favorited app is",
                                            "favorited apps are"
                                        )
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

    let footprint_drawer = render_footprint_drawer(state, view.clone(), cx);
    let deep_cleanup_panel = render_deep_cleanup_panel(state, view.clone(), cx);
    let folders_panel = render_library_folders_panel(state, view.clone(), cx);
    let external_panel = render_external_releases_panel(app_root, state, view.clone(), cx);
    let orphans_panel = render_program_files_orphans_panel(state, view.clone(), cx);

    let body = v_flex()
        .size_full()
        .min_h_0()
        .gap_3()
        .when_some(footprint_drawer, |this, el| {
            this.child(div().flex_shrink_0().w_full().child(el))
        })
        .when_some(folders_panel, |this, el| {
            this.child(div().flex_shrink_0().w_full().child(el))
        })
        .when_some(external_panel, |this, el| {
            this.child(div().flex_shrink_0().w_full().child(el))
        })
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
pub(super) fn contains_ascii_icase(haystack: &str, needle: &[u8]) -> bool {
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
    let mut list: Vec<&InstalledApp> = state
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
            if let Some(drv) = state.library_drive_filter.as_deref()
                && app
                    .drive_letter()
                    .as_deref()
                    .is_none_or(|a| !a.eq_ignore_ascii_case(drv))
            {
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
                LibraryFilter::LargeCache => state
                    .footprint_cache
                    .get(&app.effective_package_id().to_ascii_lowercase())
                    .is_some_and(|fp| fp.has_large_cache()),
            }
        })
        .map(|(_, app)| app)
        .collect();

    let eff_total = |a: &InstalledApp| -> u64 {
        state
            .footprint_cache
            .get(&a.effective_package_id().to_ascii_lowercase())
            .map(|fp| fp.total_bytes())
            .or_else(|| a.estimated_size_kb.map(|kb| kb.saturating_mul(1024)))
            .unwrap_or(0)
    };
    let eff_cache = |a: &InstalledApp| -> u64 {
        state
            .footprint_cache
            .get(&a.effective_package_id().to_ascii_lowercase())
            .map(|fp| fp.cache_bytes)
            .unwrap_or(0)
    };

    match state.library_sort {
        LibrarySort::NameAsc => {}
        LibrarySort::SizeDesc => list.sort_by_key(|a| std::cmp::Reverse(eff_total(a))),
        LibrarySort::SizeAsc => list.sort_by_key(|a| eff_total(a)),
        LibrarySort::CacheDesc => list.sort_by_key(|a| std::cmp::Reverse(eff_cache(a))),
    }
    list
}
