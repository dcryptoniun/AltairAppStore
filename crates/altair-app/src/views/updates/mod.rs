use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, animate_pop_in, badge_pill,
    filter_chip_with_hint, format_task_status_label, loading_banner, skeleton_row_list,
    sticky_page,
};
use crate::state::{
    AltairState, Screen, SelfUpdateStatus, SettingsTab, SourceScopeFilter, UpdateElevationFilter,
    UpdateSortMode,
};
use altair_core::{PackageSourceKind, QueueTask, QueueTaskKind, UpdateMode, format_bytes};
use altair_pm::ProviderHealthState;
use chrono::Utc;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

mod rows;

/// Computes an auto-adjustable grid column count for `Package source health` cards
/// that fits `available_width_px` while ensuring every row has the same number of cards.
fn compute_balanced_provider_grid_cols(item_count: usize, available_width_px: f32) -> u16 {
    if item_count <= 1 {
        return 1;
    }
    let usable = available_width_px.max(220.0);
    let max_fit = (((usable + 8.0) / 202.0).floor() as usize).clamp(1, 5);
    for cols in (1..=max_fit).rev() {
        if item_count.is_multiple_of(cols) {
            return cols as u16;
        }
    }
    1
}

fn format_last_checked(state: &AltairState) -> String {
    if let Some(at) = state.last_auto_check_at {
        let secs = Utc::now().signed_duration_since(at).num_seconds().max(0);
        if secs < 60 {
            return "Last checked just now".to_string();
        }
        let mins = secs / 60;
        if mins < 60 {
            return format!("Last checked {mins}m ago");
        }
        let hrs = mins / 60;
        return format!("Last checked {hrs}h ago");
    }
    state
        .last_refresh_at
        .as_deref()
        .map(|t| format!("Last checked {t}"))
        .unwrap_or_else(|| "Not checked yet".to_string())
}

fn plural<'a>(count: usize, singular: &'a str, plural_form: &'a str) -> &'a str {
    if count == 1 { singular } else { plural_form }
}

/// Screen 5: Updates & Auto-Update Center — compact unified summary strip, separated categories vs
/// sources, split Check Now menu, inline filter & sort, contextual bulk bar, and structured table.
pub fn render_updates(
    state: &AltairState,
    filter_input: &Entity<InputState>,
    view: Entity<AltairApp>,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let all_updates = state.actionable_updates();
    let total_updates_bytes: u64 = all_updates
        .iter()
        .map(|a| rows::update_row_bytes(state, a))
        .sum();
    let admin_updates_count = all_updates
        .iter()
        .filter(|a| a.likely_requires_admin())
        .count();
    let silent_updates_count = all_updates.len().saturating_sub(admin_updates_count);
    let desktop_updates_count = all_updates
        .iter()
        .filter(|a| SourceScopeFilter::Desktop.matches(a.effective_update_source()))
        .count();
    let dev_updates_count = all_updates
        .iter()
        .filter(|a| SourceScopeFilter::DevTools.matches(a.effective_update_source()))
        .count();

    let query_lower = state.updates_filter_text.trim().to_ascii_lowercase();
    let mut updates: Vec<_> = all_updates
        .iter()
        .copied()
        .filter(|app| {
            let eff = app.effective_update_source();
            if !state.update_scope_filter.matches(eff) {
                return false;
            }
            if state.update_provider_filter.is_some_and(|prov| eff != prov) {
                return false;
            }
            match state.update_elevation_filter {
                UpdateElevationFilter::All => {}
                UpdateElevationFilter::SilentOnly if app.likely_requires_admin() => return false,
                UpdateElevationFilter::AdminOnly if !app.likely_requires_admin() => return false,
                _ => {}
            }
            if !query_lower.is_empty() {
                let pkg = app.effective_package_id().to_ascii_lowercase();
                let name = app.name.to_ascii_lowercase();
                let pub_l = app.publisher.to_ascii_lowercase();
                let src_l = eff.display_name().to_ascii_lowercase();
                if !name.contains(&query_lower)
                    && !pkg.contains(&query_lower)
                    && !pub_l.contains(&query_lower)
                    && !src_l.contains(&query_lower)
                {
                    return false;
                }
            }
            true
        })
        .collect();

    match state.update_sort_mode {
        UpdateSortMode::Priority => {
            updates.sort_by(|a, b| {
                let prio = |app: &&altair_core::InstalledApp| -> u8 {
                    let pkg = app.effective_package_id();
                    if state.installer_host_change_for(pkg).is_some() {
                        0
                    } else if state.is_installed_app_running(app) {
                        1
                    } else if app.is_altair_app() {
                        2
                    } else if app.likely_requires_admin() {
                        4
                    } else {
                        3
                    }
                };
                prio(a).cmp(&prio(b)).then_with(|| {
                    a.name
                        .to_ascii_lowercase()
                        .cmp(&b.name.to_ascii_lowercase())
                })
            });
        }
        UpdateSortMode::Name => {
            updates.sort_by_key(|a| a.name.to_ascii_lowercase());
        }
        UpdateSortMode::SizeDesc => {
            updates.sort_by_key(|a| std::cmp::Reverse(rows::update_row_bytes(state, a)));
        }
        UpdateSortMode::Source => {
            updates.sort_by(|a, b| {
                a.effective_update_source()
                    .display_name()
                    .cmp(b.effective_update_source().display_name())
                    .then_with(|| {
                        a.name
                            .to_ascii_lowercase()
                            .cmp(&b.name.to_ascii_lowercase())
                    })
            });
        }
    }

    let active_update_tasks: Vec<&QueueTask> = state
        .queue
        .iter()
        .filter(|t| t.status.is_active() && t.kind == QueueTaskKind::Update)
        .collect();
    let altair_self_active = matches!(state.self_update, SelfUpdateStatus::Downloading { .. })
        || state.pending_self_update_after_queue;
    let queued_updates_count = active_update_tasks.len()
        + usize::from(altair_self_active && active_update_tasks.is_empty());

    let skipped_self_count = state.skipped_self_updaters_count();
    let suppressed_count = state.suppressed_updates_count();
    let can_elevate = !altair_pm::is_running_elevated();
    let failed_count = state.failed_tasks().len();

    let guards_clear = state.guard_status.is_clear();
    let guard_summary = if guards_clear {
        "Active".to_string()
    } else {
        state.guard_status.summary_reasons()
    };
    let schedule_label = state.settings.update_schedule.display_label();
    let last_checked = format_last_checked(state);

    // Provider health summary numbers for the unified strip
    let checked_providers: Vec<_> = state
        .scan_report
        .providers
        .iter()
        .filter(|e| {
            !(e.inventory_state == ProviderHealthState::Disabled
                && e.update_state == ProviderHealthState::Disabled)
        })
        .collect();
    let failed_providers_count = checked_providers
        .iter()
        .filter(|e| {
            e.update_state == ProviderHealthState::ScanFailed
                || e.inventory_state == ProviderHealthState::ScanFailed
        })
        .count();
    let degraded_providers_count = checked_providers
        .iter()
        .filter(|e| {
            matches!(
                e.update_state,
                ProviderHealthState::Unavailable | ProviderHealthState::OfflineSkipped
            ) || matches!(
                e.inventory_state,
                ProviderHealthState::Unavailable | ProviderHealthState::OfflineSkipped
            )
        })
        .count();
    let operational_providers_count = checked_providers
        .len()
        .saturating_sub(failed_providers_count + degraded_providers_count);

    let show_policy_notice = !state.settings.update_policy_notice_dismissed
        && state.settings.update_mode == UpdateMode::Notify
        && !state.settings.is_auto_update_enabled();

    let checking_gh = state.checking_all_github_repos;
    let all_updates_len = all_updates.len();
    let v_check = view.clone();
    let v_check_gh = view.clone();
    let v_check_guards = view.clone();
    let v_all = view.clone();
    let v_silent = view.clone();
    let v_admin_all = view.clone();
    let v_set = view.clone();
    let v_skip_self = view.clone();
    let v_toggle_health = view.clone();
    let v_filt_silent = view.clone();
    let v_filt_admin = view.clone();
    let v_manage_ign = view.clone();
    let v_sel_upd = view.clone();
    let v_sel_skip = view.clone();
    let v_sel_pin = view.clone();
    let v_sel_ign = view.clone();
    let v_sel_clr = view.clone();

    let header_subtitle = if all_updates.is_empty() && queued_updates_count > 0 {
        format!(
            "{queued_updates_count} {} active in Activity Queue • {last_checked}",
            plural(queued_updates_count, "update", "updates")
        )
    } else if all_updates.is_empty() {
        format!("All checked sources are up to date • {last_checked}")
    } else {
        let mut s = format!(
            "{} pending {} ready to review • {last_checked} • Respecting pinned versions & smart guards",
            all_updates.len(),
            plural(all_updates.len(), "update", "updates")
        );
        if skipped_self_count > 0 {
            s.push_str(&format!(" • {skipped_self_count} self-updater skipped"));
        }
        s
    };

    // Unified 3-column summary strip (replaces 4 KPI cards + Policy bar + Source Health bar).
    let summary_strip = {
        let elev_filter = state.update_elevation_filter;
        let strip_border = if failed_providers_count > 0 {
            cx.theme().danger.opacity(0.45)
        } else if !guards_clear || !state.is_effective_online() {
            cx.theme().warning.opacity(0.45)
        } else {
            cx.theme().border
        };
        let health_label = if checked_providers.is_empty() {
            "Sources not scanned".to_string()
        } else if failed_providers_count > 0 {
            format!("{failed_providers_count} failed • {operational_providers_count} operational")
        } else if degraded_providers_count > 0 {
            format!(
                "{degraded_providers_count} offline • {operational_providers_count} operational"
            )
        } else {
            format!(
                "{operational_providers_count} {} operational",
                plural(operational_providers_count, "source", "sources")
            )
        };
        let health_color = if failed_providers_count > 0 {
            cx.theme().danger
        } else if degraded_providers_count > 0 {
            cx.theme().warning
        } else {
            cx.theme().muted_foreground
        };
        let health_expanded = state.updates_health_expanded;

        h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .rounded(px(12.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(strip_border)
            .py_2p5()
            // Col 1: Pending Updates & Download Size
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(190.0))
                    .items_center()
                    .gap_2p5()
                    .px_4()
                    .border_r_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .child(
                        Icon::new(IconName::ArrowUp).text_color(if all_updates.is_empty() {
                            cx.theme().success
                        } else {
                            cx.theme().primary
                        }),
                    )
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(if all_updates.is_empty() {
                                        "All Up to Date".to_string()
                                    } else {
                                        format!(
                                            "{} Pending {}",
                                            all_updates.len(),
                                            plural(all_updates.len(), "Update", "Updates")
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if total_updates_bytes > 0 {
                                        format!("~{} total", format_bytes(total_updates_bytes))
                                    } else {
                                        "No pending downloads".to_string()
                                    }),
                            ),
                    ),
            )
            // Col 2: Interactive UAC Split (Click to filter Silent vs Admin)
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(230.0))
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .border_r_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .id("upd-strip-silent")
                                    .cursor_pointer()
                                    .gap_1p5()
                                    .items_center()
                                    .px_1p5()
                                    .py(px(1.0))
                                    .rounded(px(6.0))
                                    .bg(if elev_filter == UpdateElevationFilter::SilentOnly {
                                        cx.theme().success.opacity(0.18)
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .hover(|s| s.bg(cx.theme().success.opacity(0.12)))
                                    .on_click(move |_, _, cx| {
                                        v_filt_silent.update(cx, |app, cx| {
                                            app.state.update_elevation_filter =
                                                if app.state.update_elevation_filter
                                                    == UpdateElevationFilter::SilentOnly
                                                {
                                                    UpdateElevationFilter::All
                                                } else {
                                                    UpdateElevationFilter::SilentOnly
                                                };
                                            cx.notify();
                                        });
                                    })
                                    .child(badge_pill(
                                        &silent_updates_count.to_string(),
                                        cx.theme().success,
                                        cx.theme().success.opacity(0.18),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(cx.theme().foreground)
                                            .child("Silent (No UAC)"),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .id("upd-strip-admin")
                                    .cursor_pointer()
                                    .gap_1p5()
                                    .items_center()
                                    .px_1p5()
                                    .py(px(1.0))
                                    .rounded(px(6.0))
                                    .bg(if elev_filter == UpdateElevationFilter::AdminOnly {
                                        cx.theme().warning.opacity(0.18)
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .hover(|s| s.bg(cx.theme().warning.opacity(0.12)))
                                    .on_click(move |_, _, cx| {
                                        v_filt_admin.update(cx, |app, cx| {
                                            app.state.update_elevation_filter =
                                                if app.state.update_elevation_filter
                                                    == UpdateElevationFilter::AdminOnly
                                                {
                                                    UpdateElevationFilter::All
                                                } else {
                                                    UpdateElevationFilter::AdminOnly
                                                };
                                            cx.notify();
                                        });
                                    })
                                    .child(badge_pill(
                                        &admin_updates_count.to_string(),
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.18),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(cx.theme().foreground)
                                            .child("Requires Admin"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if elev_filter == UpdateElevationFilter::All {
                                cx.theme().muted_foreground
                            } else {
                                cx.theme().primary
                            })
                            .child(if elev_filter == UpdateElevationFilter::All {
                                "Click to filter"
                            } else {
                                "Filtered"
                            }),
                    ),
            )
            // Col 3: Smart Guards, Schedule & Provider Health
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(230.0))
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(Icon::new(IconName::ShieldCheck).xsmall().text_color(
                                        if !state.is_effective_online() || !guards_clear {
                                            cx.theme().warning
                                        } else {
                                            cx.theme().success
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .truncate()
                                            .child(if !state.is_effective_online() {
                                                "Offline — Paused".to_string()
                                            } else if guards_clear {
                                                "Smart Guards: Active".to_string()
                                            } else {
                                                format!("Paused: {guard_summary}")
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(format!("Checks: {schedule_label}")),
                            ),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .gap_0p5()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(health_color)
                                    .child(health_label),
                            )
                            .when(!state.scan_report.providers.is_empty(), |col| {
                                col.child(
                                    Button::new("upd-strip-manage-health")
                                        .ghost()
                                        .xsmall()
                                        .icon(if health_expanded {
                                            IconName::ChevronUp
                                        } else {
                                            IconName::ChevronDown
                                        })
                                        .label(if health_expanded { "Hide" } else { "Manage" })
                                        .on_click(move |_, _, cx| {
                                            v_toggle_health.update(cx, |app, cx| {
                                                app.state.updates_health_expanded =
                                                    !app.state.updates_health_expanded;
                                                cx.notify();
                                            });
                                        }),
                                )
                            }),
                    ),
            )
    };

    // Collapsible Provider Health Details Grid (only shown when expanded via `Manage`).
    let provider_health_drawer: Option<AnyElement> = if state.updates_health_expanded
        && !state.scan_report.providers.is_empty()
    {
        let sidebar_width = if state.settings.sidebar_collapsed {
            48.0
        } else {
            220.0
        };
        let available_health_width =
            (window.viewport_size().width.as_f32() - sidebar_width - 80.0).max(220.0);
        let grid_cols = compute_balanced_provider_grid_cols(
            state.scan_report.providers.len(),
            available_health_width,
        );
        let v_rescan_health = view.clone();
        let v_health_settings = view.clone();

        Some(
            v_flex()
                .gap_2p5()
                .px_4()
                .py_3()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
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
                                .child("Package Source Health"),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .child(
                                    Button::new("upd-health-rescan")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::RefreshCw)
                                        .disabled(state.scanning_inventory)
                                        .label("Rescan All")
                                        .on_click(move |_, _, cx| {
                                            v_rescan_health.update(cx, |app, cx| {
                                                app.refresh_installed_inventory(true, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("upd-health-settings")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::Settings)
                                        .label("Manage Sources")
                                        .on_click(move |_, _, cx| {
                                            v_health_settings.update(cx, |app, cx| {
                                                app.state.settings_tab = SettingsTab::PackagesHooks;
                                                app.navigate(Screen::Settings, cx);
                                            });
                                        }),
                                ),
                        ),
                )
                .child(div().grid().grid_cols(grid_cols).gap_2().w_full().children(
                    state.scan_report.providers.iter().map(|entry| {
                        let prov_src = entry.source;
                        let worst_state = if entry.update_state == ProviderHealthState::ScanFailed
                            || entry.inventory_state == ProviderHealthState::ScanFailed
                        {
                            ProviderHealthState::ScanFailed
                        } else if entry.update_state == ProviderHealthState::OfflineSkipped
                            || entry.inventory_state == ProviderHealthState::OfflineSkipped
                        {
                            ProviderHealthState::OfflineSkipped
                        } else if entry.update_state == ProviderHealthState::Unavailable
                            || entry.inventory_state == ProviderHealthState::Unavailable
                        {
                            ProviderHealthState::Unavailable
                        } else if entry.inventory_state == ProviderHealthState::Disabled {
                            ProviderHealthState::Disabled
                        } else {
                            entry.update_state
                        };
                        let badge_color = match worst_state {
                            ProviderHealthState::Ready => cx.theme().success,
                            ProviderHealthState::ScanFailed => cx.theme().danger,
                            ProviderHealthState::Unavailable
                            | ProviderHealthState::OfflineSkipped => cx.theme().warning,
                            ProviderHealthState::Disabled | ProviderHealthState::NotScanned => {
                                cx.theme().muted_foreground
                            }
                        };
                        let freshness = entry.freshness_label();
                        let detail_line = entry
                            .error_summary
                            .clone()
                            .map(|err| format!("{err} • {freshness}"))
                            .unwrap_or_else(|| {
                                let u_word = plural(entry.update_count, "update", "updates");
                                format!(
                                    "{} installed • {} {u_word} • {freshness}",
                                    entry.inventory_count, entry.update_count
                                )
                            });
                        let retrying = state.retrying_provider == Some(prov_src);
                        let can_retry = worst_state == ProviderHealthState::ScanFailed
                            && prov_src != PackageSourceKind::GitHub;
                        let v_retry = view.clone();

                        h_flex()
                            .w_full()
                            .min_w_0()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .rounded(px(8.0))
                            .bg(cx.theme().secondary.opacity(0.6))
                            .border_1()
                            .border_color(cx.theme().border.opacity(0.45))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .items_center()
                                            .justify_between()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .truncate()
                                                    .child(entry.label.clone()),
                                            )
                                            .child(badge_pill(
                                                worst_state.label(),
                                                badge_color,
                                                badge_color.opacity(0.14),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(detail_line),
                                    ),
                            )
                            .when(can_retry, |row| {
                                row.child(
                                    Button::new(SharedString::from(format!(
                                        "upd-retry-prov-{prov_src:?}"
                                    )))
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::RefreshCw)
                                    .loading(retrying)
                                    .label("Retry")
                                    .on_click(
                                        move |_, _, cx| {
                                            v_retry.update(cx, |app, cx| {
                                                app.retry_provider_scan(prov_src, cx);
                                            });
                                        },
                                    ),
                                )
                            })
                    }),
                ))
                .into_any_element(),
        )
    } else {
        None
    };

    // Header + Summary Strip + Category Tabs + Toolbar
    let sel_count = state.selected_update_ids.len();
    let v_all_cat = view.clone();
    let v_src_menu = view.clone();
    let v_sort_menu = view.clone();
    let current_source_lbl = state
        .update_provider_filter
        .map(|s| {
            if s == PackageSourceKind::GitHub {
                "GitHub Releases".to_string()
            } else {
                s.display_name().to_string()
            }
        })
        .unwrap_or_else(|| "All Sources".to_string());
    let source_items: Vec<(PackageSourceKind, String, usize, bool)> = state
        .scan_report
        .providers
        .iter()
        .filter_map(|e| {
            let src = e.source;
            if src == PackageSourceKind::Unknown {
                return None;
            }
            let cnt = all_updates
                .iter()
                .filter(|a| a.effective_update_source() == src)
                .count();
            let failed = e.update_state == ProviderHealthState::ScanFailed
                || e.inventory_state == ProviderHealthState::ScanFailed;
            if cnt == 0 && state.update_provider_filter != Some(src) && !failed {
                return None;
            }
            let lbl = if src == PackageSourceKind::GitHub {
                "GitHub Releases".to_string()
            } else {
                src.display_name().to_string()
            };
            Some((src, lbl, cnt, failed))
        })
        .collect();
    let current_sort = state.update_sort_mode;
    let current_prov = state.update_provider_filter;

    let header = v_flex()
        .gap_3()
        .w_full()
        .when(state.scanning_inventory, |this| {
            this.child(loading_banner(
                "Scanning enabled package managers, global developer tools, and linked GitHub releases...",
                cx,
            ))
        })
        // Crisp single-row header
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child("Updates"),
                                )
                                .when(!all_updates.is_empty(), |row| {
                                    row.child(badge_pill(
                                        &all_updates.len().to_string(),
                                        cx.theme().primary,
                                        cx.theme().primary.opacity(0.18),
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(header_subtitle),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        // Primary Update All (+ Silent Only dropdown when both exist)
                        .when(!all_updates.is_empty(), |row| {
                            let all_lbl = format!("Update All ({})", all_updates.len());
                            if silent_updates_count > 0 && admin_updates_count > 0 {
                                let v_a = v_all.clone();
                                let v_s = v_silent.clone();
                                row.child(
                                    h_flex()
                                        .items_center()
                                        .gap(px(1.0))
                                        .child(
                                            Button::new("upd-all")
                                                .primary()
                                                .small()
                                                .icon(IconName::ArrowUp)
                                                .label(all_lbl)
                                                .tooltip("Preview all pending updates before queueing")
                                                .on_click(move |_, _, cx| {
                                                    v_a.update(cx, |app, cx| {
                                                        app.open_update_plan_all(cx)
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("upd-all-menu")
                                                .primary()
                                                .small()
                                                .icon(IconName::ChevronDown)
                                                .tooltip("Update options (including Silent No-UAC only)")
                                                .dropdown_menu(move |menu, _, _| {
                                                    let va = v_all.clone();
                                                    let vs = v_s.clone();
                                                    menu.item(
                                                        PopupMenuItem::new(format!(
                                                            "Update All ({all_updates_len})"
                                                        ))
                                                        .icon(IconName::ArrowUp)
                                                        .on_click(move |_, _, cx| {
                                                            va.update(cx, |app, cx| {
                                                                app.open_update_plan_all(cx)
                                                            });
                                                        }),
                                                    )
                                                    .item(
                                                        PopupMenuItem::new(format!(
                                                            "Update Silent Only ({silent_updates_count})"
                                                        ))
                                                        .icon(IconName::ShieldCheck)
                                                        .on_click(move |_, _, cx| {
                                                            vs.update(cx, |app, cx| {
                                                                app.open_update_plan_silent(cx)
                                                            });
                                                        }),
                                                    )
                                                }),
                                        ),
                                )
                            } else {
                                row.child(
                                    Button::new("upd-all")
                                        .primary()
                                        .small()
                                        .icon(IconName::ArrowUp)
                                        .label(all_lbl)
                                        .tooltip("Preview all pending updates before queueing")
                                        .on_click(move |_, _, cx| {
                                            v_all.update(cx, |app, cx| {
                                                app.open_update_plan_all(cx)
                                            });
                                        }),
                                )
                            }
                        })
                        // Consolidated Check Now split button (all 3 refresh triggers in one home)
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(1.0))
                                .child(
                                    Button::new("upd-check")
                                        .outline()
                                        .small()
                                        .icon(IconName::RefreshCw)
                                        .disabled(state.scanning_inventory)
                                        .label(state.t("updates-check-now"))
                                        .tooltip("Refresh all enabled package managers and dev tools")
                                        .on_click(move |_, _, cx| {
                                            v_check.update(cx, |app, cx| {
                                                app.refresh_installed_inventory(true, cx)
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("upd-check-menu")
                                        .outline()
                                        .small()
                                        .icon(IconName::ChevronDown)
                                        .tooltip("More check options (GitHub Releases, Smart Guards)")
                                        .dropdown_menu(move |menu, _, _| {
                                            let vg = v_check_gh.clone();
                                            let vs = v_check_guards.clone();
                                            menu.min_w(px(210.0))
                                                .item(
                                                    PopupMenuItem::new(
                                                        if checking_gh {
                                                            "Checking GitHub Releases..."
                                                        } else {
                                                            "Check GitHub Releases"
                                                        },
                                                    )
                                                    .icon(IconName::Github)
                                                    .on_click(move |_, _, cx| {
                                                        vg.update(cx, |app, cx| {
                                                            app.check_custom_github_updates_with_options(
                                                                true, cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("Re-check Smart Guards")
                                                        .icon(IconName::ShieldCheck)
                                                        .on_click(move |_, _, cx| {
                                                            vs.update(cx, |app, cx| {
                                                                app.recheck_guards_and_processes(cx);
                                                            });
                                                        }),
                                                )
                                        }),
                                ),
                        )
                        .when(can_elevate && failed_count > 0, |row| {
                            row.child(
                                Button::new("upd-retry-admin-all")
                                    .outline()
                                    .small()
                                    .icon(IconName::ShieldCheck)
                                    .label(format!("Retry Admin ({failed_count})"))
                                    .on_click(move |_, window, cx| {
                                        v_admin_all.update(cx, |app, cx| {
                                            app.retry_all_failed_as_admin(window, cx);
                                        });
                                    }),
                            )
                        })
                        // Inline Skip self-updating toggle
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .px_1()
                                .child(
                                    Switch::new("upd-skip-self-inline")
                                        .checked(state.settings.auto_ignore_self_updaters)
                                        .tooltip(if skipped_self_count > 0 {
                                            format!(
                                                "Skipping {skipped_self_count} self-updating {}: {}",
                                                plural(skipped_self_count, "app", "apps"),
                                                state.skipped_self_updaters_summary().join(", ")
                                            )
                                        } else {
                                            "Skip self-updating apps (Discord, VS Code, Chrome, etc.) in Updates & auto-updates".to_string()
                                        })
                                        .on_change(move |val, _, cx| {
                                            let enabled = *val;
                                            v_skip_self.update(cx, |app, cx| {
                                                app.state.settings.auto_ignore_self_updaters =
                                                    enabled;
                                                app.state.save_settings();
                                                app.sync_tray_status();
                                                app.audit_setting_change(
                                                    "Skip Self-Updating Apps",
                                                    if enabled { "Enabled" } else { "Disabled" },
                                                );
                                                cx.notify();
                                            });
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Skip self-updating"),
                                ),
                        )
                        .child(
                            Button::new("upd-open-settings")
                                .ghost()
                                .small()
                                .icon(IconName::Settings)
                                .label("Settings")
                                .tooltip("Configure Auto-Update Policy & Smart Guards")
                                .on_click(move |_, _, cx| {
                                    v_set.update(cx, |app, cx| {
                                        app.state.settings_tab = SettingsTab::UpdatesGuards;
                                        app.navigate(Screen::Settings, cx);
                                    });
                                }),
                        ),
                ),
        )
        // Unified 3-column Summary Strip
        .child(summary_strip)
        // Clean Category Tabs (strictly separated from Source dropdown)
        .child(
            h_flex()
                .gap_1p5()
                .flex_wrap()
                .items_center()
                .child(filter_chip_with_hint(
                    "upd-cat-all",
                    &format!("All ({})", all_updates.len()),
                    state.update_scope_filter == SourceScopeFilter::All,
                    None,
                    Some("Show pending updates across all categories"),
                    cx,
                    move |_, cx| {
                        v_all_cat.update(cx, |app, cx| {
                            app.state.update_scope_filter = SourceScopeFilter::All;
                            cx.notify();
                        });
                    },
                ))
                .children(
                    [
                        (
                            SourceScopeFilter::Desktop,
                            "Desktop & Store",
                            desktop_updates_count,
                            "WinGet, Microsoft Store, Scoop, Chocolatey, and GitHub Releases",
                        ),
                        (
                            SourceScopeFilter::DevTools,
                            "Dev Tools",
                            dev_updates_count,
                            "Global developer toolchains (npm, pipx, uv, .NET, Cargo, etc.)",
                        ),
                    ]
                    .into_iter()
                    .map(|(sc_flt, lbl, cnt, hint)| {
                        let v_sc = view.clone();
                        let active = state.update_scope_filter == sc_flt;
                        filter_chip_with_hint(
                            &format!("upd-scope-{sc_flt:?}"),
                            &format!("{lbl} ({cnt})"),
                            active,
                            None,
                            Some(hint),
                            cx,
                            move |_, cx| {
                                v_sc.update(cx, |app, cx| {
                                    app.state.update_scope_filter = if active {
                                        SourceScopeFilter::All
                                    } else {
                                        sc_flt
                                    };
                                    cx.notify();
                                });
                            },
                        )
                        .when(cnt == 0 && !active, |c| c.opacity(0.55))
                    }),
                ),
        )
        // Single-line Filter & Sort Toolbar + Contextual Bulk Actions (hidden when 0 selected)
        .child(
            h_flex()
                .w_full()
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
                            div().w(px(230.0)).child(
                                Input::new(filter_input)
                                    .small()
                                    .cleanable(true)
                                    .prefix(
                                        Icon::new(IconName::Search)
                                            .xsmall()
                                            .text_color(cx.theme().muted_foreground),
                                    ),
                            ),
                        )
                        .child(
                            Button::new("upd-source-dropdown")
                                .outline()
                                .small()
                                .label(format!("{current_source_lbl}  ▾"))
                                .tooltip("Filter updates by package source")
                                .dropdown_menu(move |menu, _, _| {
                                    let v_all = v_src_menu.clone();
                                    let mut m = menu.min_w(px(200.0)).item(
                                        PopupMenuItem::new("All Sources")
                                            .checked(current_prov.is_none())
                                            .on_click(move |_, _, cx| {
                                                v_all.update(cx, |app, cx| {
                                                    app.state.update_provider_filter = None;
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                    for (src, lbl, cnt, failed) in &source_items {
                                        let s = *src;
                                        let v_pick = v_src_menu.clone();
                                        let display = if *failed {
                                            format!("{lbl} ({cnt}) • Failed")
                                        } else {
                                            format!("{lbl} ({cnt})")
                                        };
                                        m = m.item(
                                            PopupMenuItem::new(display)
                                                .checked(current_prov == Some(s))
                                                .on_click(move |_, _, cx| {
                                                    v_pick.update(cx, |app, cx| {
                                                        app.state.update_provider_filter = Some(s);
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    m
                                }),
                        )
                        .child(
                            Button::new("upd-sort-dropdown")
                                .outline()
                                .small()
                                .icon(IconName::ArrowUpDown)
                                .label(format!("Sort: {}  ▾", current_sort.label()))
                                .tooltip("Sort pending updates")
                                .dropdown_menu(move |menu, _, _| {
                                    let mut m = menu;
                                    for mode in [
                                        UpdateSortMode::Priority,
                                        UpdateSortMode::Name,
                                        UpdateSortMode::SizeDesc,
                                        UpdateSortMode::Source,
                                    ] {
                                        let v_pick = v_sort_menu.clone();
                                        m = m.item(
                                            PopupMenuItem::new(mode.label())
                                                .checked(current_sort == mode)
                                                .on_click(move |_, _, cx| {
                                                    v_pick.update(cx, |app, cx| {
                                                        app.state.update_sort_mode = mode;
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    m
                                }),
                        )
                        .when(suppressed_count > 0, |row| {
                            row.child(
                                Button::new("upd-show-ignored")
                                    .ghost()
                                    .small()
                                    .icon(IconName::EyeOff)
                                    .label(format!("Show Ignored ({suppressed_count})"))
                                    .tooltip("Review ignored apps & skipped versions in Library")
                                    .on_click(move |_, _, cx| {
                                        v_manage_ign.update(cx, |app, cx| {
                                            app.open_ignore_list_in_library(cx);
                                        });
                                    }),
                            )
                        }),
                )
                .when(sel_count > 0, |row| {
                    row.child(animate_pop_in(
                        "upd-sel-bar-anim",
                        state.effective_reduced_motion(),
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .items_center()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{sel_count} selected")),
                            )
                            .child(
                                Button::new("upd-sel-run")
                                    .primary()
                                    .small()
                                    .icon(IconName::ArrowUp)
                                    .label(format!("Update Selected ({sel_count})"))
                                    .on_click(move |_, _, cx| {
                                        v_sel_upd.update(cx, |app, cx| {
                                            app.open_update_plan_selected(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("upd-sel-skip")
                                    .outline()
                                    .small()
                                    .label("Skip Update")
                                    .on_click(move |_, _, cx| {
                                        v_sel_skip.update(cx, |app, cx| {
                                            app.skip_selected_update_rows(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("upd-sel-pin")
                                    .outline()
                                    .small()
                                    .label("Pin Version")
                                    .on_click(move |_, _, cx| {
                                        v_sel_pin.update(cx, |app, cx| {
                                            app.pin_selected_update_rows(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("upd-sel-ign")
                                    .outline()
                                    .small()
                                    .label("Ignore")
                                    .on_click(move |_, _, cx| {
                                        v_sel_ign.update(cx, |app, cx| {
                                            app.ignore_selected_update_rows(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("upd-sel-clr")
                                    .ghost()
                                    .small()
                                    .icon(IconName::X)
                                    .label("Clear")
                                    .on_click(move |_, _, cx| {
                                        v_sel_clr.update(cx, |app, cx| {
                                            app.state.selected_update_ids.clear();
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ))
                }),
        );

    // Queue Handoff Banner (only when updates are actively running/queued)
    let queue_handoff_banner: Option<AnyElement> = if !active_update_tasks.is_empty()
        || altair_self_active
    {
        let v_open_q = view.clone();
        let preview_parts: Vec<String> = active_update_tasks
            .iter()
            .take(3)
            .map(|t| format!("{} ({})", t.app_name, format_task_status_label(t)))
            .collect();
        let extra = active_update_tasks
            .len()
            .saturating_sub(preview_parts.len());
        let mut summary_names = preview_parts.join(", ");
        if extra > 0 {
            summary_names.push_str(&format!(" +{extra} more"));
        }
        if altair_self_active {
            let note = if state.pending_self_update_after_queue {
                "Altair Self-Update (Waiting for queue)"
            } else {
                "Altair Self-Update (Downloading)"
            };
            if summary_names.is_empty() {
                summary_names = note.to_string();
            } else {
                summary_names.push_str(&format!(", {note}"));
            }
        }
        Some(animate_pop_in(
            "upd-handoff-anim",
            state.effective_reduced_motion(),
            div()
                .px_4()
                .py_2p5()
                .rounded(px(12.0))
                .bg(cx.theme().primary.opacity(0.10))
                .border_1()
                .border_color(cx.theme().primary.opacity(0.4))
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_2p5()
                                .items_center()
                                .flex_1()
                                .min_w(px(220.0))
                                .child(Spinner::new().small().color(cx.theme().primary))
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(format!(
                                                    "{queued_updates_count} {} in Activity Queue: {summary_names}",
                                                    plural(queued_updates_count, "update", "updates")
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("Track live download and install progress in Activity Queue."),
                                        ),
                                ),
                        )
                        .child(
                            Button::new("upd-open-queue-btn")
                                .primary()
                                .small()
                                .icon(IconName::Inbox)
                                .label("Open Activity Queue")
                                .on_click(move |_, _, cx| {
                                    v_open_q.update(cx, |app, cx| {
                                        app.navigate(Screen::Queue, cx);
                                    });
                                }),
                        ),
                ),
        ))
    } else {
        None
    };

    // First-run Notify Me notice (dismissable)
    let policy_notice_card: Option<AnyElement> = if show_policy_notice {
        let v_dismiss = view.clone();
        let v_open_set = view.clone();
        Some(
            div()
                .px_4()
                .py_2p5()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().primary.opacity(0.32))
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_1()
                                .min_w(px(240.0))
                                .child(Icon::new(IconName::Info).small().text_color(cx.theme().primary))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Altair uses Notify Me by default so you review changes before anything installs. Change this anytime in Settings."),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .child(
                                    Button::new("upd-policy-settings")
                                        .outline()
                                        .xsmall()
                                        .label("Settings")
                                        .on_click(move |_, _, cx| {
                                            v_open_set.update(cx, |app, cx| {
                                                app.state.settings_tab = SettingsTab::UpdatesGuards;
                                                app.navigate(Screen::Settings, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("upd-policy-dismiss")
                                        .outline()
                                        .xsmall()
                                        .label("Got it")
                                        .on_click(move |_, _, cx| {
                                            v_dismiss.update(cx, |app, cx| {
                                                app.dismiss_update_policy_notice(cx);
                                            });
                                        }),
                                ),
                        ),
                )
                .into_any_element(),
        )
    } else {
        None
    };

    let reduced_motion = state.effective_reduced_motion();
    let has_provider_failures = failed_providers_count > 0;
    let has_handoff_banner = queue_handoff_banner.is_some();
    let has_active_filter = state.update_scope_filter != SourceScopeFilter::All
        || state.update_provider_filter.is_some()
        || state.update_elevation_filter != UpdateElevationFilter::All
        || !query_lower.is_empty();

    let update_list: AnyElement = if updates.is_empty() {
        if has_active_filter && !all_updates.is_empty() {
            let v_reset = view.clone();
            let inp_clr = filter_input.clone();
            EmptyState::new(
                "upd-empty-filtered",
                IconName::FunnelX,
                state.t("empty-filtered-title"),
                state.t("empty-updates-filtered-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Neutral)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-show-all")
                    .outline()
                    .small()
                    .label(state.t("empty-updates-filtered-cta"))
                    .on_click(move |_, window, cx| {
                        let ic = inp_clr.clone();
                        v_reset.update(cx, |app, cx| {
                            app.state.update_provider_filter = None;
                            app.state.update_scope_filter = SourceScopeFilter::All;
                            app.state.update_elevation_filter = UpdateElevationFilter::All;
                            app.state.updates_filter_text.clear();
                            ic.update(cx, |inp, cx| inp.set_value("", window, cx));
                            cx.notify();
                        });
                    }),
            )
            .render(cx)
        } else if queued_updates_count > 0 && has_handoff_banner {
            div().into_any_element()
        } else if queued_updates_count > 0 {
            let v_open_q = view.clone();
            EmptyState::new(
                "upd-empty-queued",
                IconName::ListChecks,
                state.t("empty-updates-queued-title"),
                state.t("empty-updates-queued-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Primary)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-open-queue")
                    .primary()
                    .small()
                    .icon(IconName::Inbox)
                    .label(state.t("empty-updates-queued-cta"))
                    .on_click(move |_, _, cx| {
                        v_open_q.update(cx, |app, cx| app.navigate(Screen::Queue, cx));
                    }),
            )
            .render(cx)
        } else if state.scanning_inventory && state.scan_report.providers.is_empty() {
            skeleton_row_list("upd-skel", 6, 58.0, reduced_motion, cx).into_any_element()
        } else if !state.is_effective_online() {
            EmptyState::new(
                "upd-empty-offline",
                IconName::WifiOff,
                state.t("empty-offline-title"),
                state.t("empty-offline-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Warning)
            .reduced_motion(reduced_motion)
            .render(cx)
        } else if has_provider_failures {
            let v_retry_scan = view.clone();
            EmptyState::new(
                "upd-empty-scan-failed",
                IconName::TriangleAlert,
                state.t("empty-scan-failed-title"),
                state.t("empty-scan-failed-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Danger)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-retry-scan")
                    .outline()
                    .small()
                    .icon(IconName::RefreshCw)
                    .disabled(state.scanning_inventory)
                    .label(state.t("empty-scan-failed-cta"))
                    .on_click(move |_, _, cx| {
                        v_retry_scan.update(cx, |app, cx| {
                            app.refresh_installed_inventory(true, cx);
                        });
                    }),
            )
            .render(cx)
        } else if suppressed_count > 0 {
            let v_open_ign = view.clone();
            EmptyState::new(
                "upd-empty-suppressed",
                IconName::EyeOff,
                state.t("empty-updates-suppressed-title"),
                state.tf(
                    "empty-updates-suppressed-desc",
                    &[(
                        "count",
                        altair_core::FluentValue::from(suppressed_count as i64),
                    )],
                ),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Neutral)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-manage-ign")
                    .outline()
                    .small()
                    .icon(IconName::EyeOff)
                    .label(state.tf(
                        "empty-updates-suppressed-cta",
                        &[(
                            "count",
                            altair_core::FluentValue::from(suppressed_count as i64),
                        )],
                    ))
                    .on_click(move |_, _, cx| {
                        v_open_ign.update(cx, |app, cx| {
                            app.open_ignore_list_in_library(cx);
                        });
                    }),
            )
            .render(cx)
        } else {
            let v_recheck = view.clone();
            EmptyState::new(
                "upd-empty-clean",
                IconName::CircleCheck,
                state.t("empty-updates-clean-title"),
                state.t("empty-updates-clean-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Success)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-check")
                    .outline()
                    .small()
                    .icon(IconName::RefreshCw)
                    .disabled(state.scanning_inventory)
                    .label(state.t("empty-updates-clean-cta"))
                    .on_click(move |_, _, cx| {
                        v_recheck.update(cx, |app, cx| {
                            app.refresh_installed_inventory(true, cx);
                        });
                    }),
            )
            .render(cx)
        }
    } else {
        rows::render_update_rows(state, &updates, view.clone(), cx)
    };

    let body = v_flex()
        .gap_3()
        .flex_1()
        .w_full()
        .when_some(provider_health_drawer, |this, el| this.child(el))
        .when_some(queue_handoff_banner, |this, el| this.child(el))
        .when_some(policy_notice_card, |this, el| this.child(el))
        .child(update_list);

    sticky_page(
        "scroll-updates",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::compute_balanced_provider_grid_cols;

    #[test]
    fn provider_health_grid_always_produces_equal_rows() {
        for count in [1_usize, 4, 6, 8, 9, 10, 12, 15, 16] {
            for width in [320.0_f32, 600.0, 940.0, 1180.0, 1620.0] {
                let cols = compute_balanced_provider_grid_cols(count, width) as usize;
                assert!((1..=5).contains(&cols));
                assert_eq!(
                    count % cols,
                    0,
                    "count={count} width={width} picked cols={cols} with uneven last row"
                );
            }
        }
    }

    #[test]
    fn provider_health_grid_scales_up_with_width_for_fifteen_sources() {
        assert_eq!(compute_balanced_provider_grid_cols(15, 360.0), 1);
        assert_eq!(compute_balanced_provider_grid_cols(15, 620.0), 3);
        assert_eq!(compute_balanced_provider_grid_cols(15, 940.0), 3);
        assert_eq!(compute_balanced_provider_grid_cols(15, 1160.0), 5);
    }
}
