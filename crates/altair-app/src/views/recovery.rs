use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill, sticky_page_viewport,
};
use crate::state::SettingsTab;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Dedicated sidebar screen for managing Windows System Restore Points (`srclient.dll` +
/// `Get-ComputerRestorePoint` + `rstrui.exe`) and quick access to Uninstall Quarantine backups.
pub fn render_recovery(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let is_elevated = altair_pm::is_running_elevated();
    let status = state.restore_points_status.as_ref();
    let points = status.map(|s| s.points.as_slice()).unwrap_or(&[]);
    let total_points = points.len();
    let altair_points = points.iter().filter(|p| p.is_altair()).count();
    let quarantine_count = state.uninstall_backup_sessions.len();
    let quarantine_mb = state
        .uninstall_backup_sessions
        .iter()
        .map(|s| s.total_bytes)
        .sum::<u64>() as f64
        / (1024.0 * 1024.0);

    let v_refresh = view.clone();
    let v_rstrui = view.clone();
    let v_prot = view.clone();
    let v_create = view.clone();
    let v_open_q = view.clone();
    let v_audit = view.clone();

    let header = v_flex()
        .gap_2()
        .w_full()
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
                                .child(state.t("recovery-title")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(state.t("recovery-subtitle")),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("rec-open-rstrui")
                                .outline()
                                .small()
                                .icon(IconName::RotateCcw)
                                .label(state.t("recovery-open-rstrui"))
                                .tooltip("Launch Microsoft's official System Restore wizard (rstrui.exe)")
                                .on_click(move |_, _, cx| {
                                    v_rstrui.update(cx, |app, cx| {
                                        app.open_rstrui_wizard(cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("rec-open-prot")
                                .outline()
                                .small()
                                .icon(IconName::Settings)
                                .label("System Protection…")
                                .tooltip("Configure System Restore drives, enablement, and disk quota")
                                .on_click(move |_, _, cx| {
                                    v_prot.update(cx, |app, cx| {
                                        app.open_system_protection(cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("rec-refresh")
                                .primary()
                                .small()
                                .icon(IconName::RefreshCw)
                                .loading(state.loading_restore_points)
                                .disabled(state.loading_restore_points)
                                .label(if is_elevated {
                                    "Refresh"
                                } else {
                                    "Refresh (Admin)"
                                })
                                .tooltip("Query existing Windows System Restore Points (uses a single UAC prompt if not elevated)")
                                .on_click(move |_, _, cx| {
                                    v_refresh.update(cx, |app, cx| {
                                        app.refresh_restore_points(cx);
                                    });
                                }),
                        ),
                ),
        );

    let protection_card = {
        let (state_lbl, state_fg, state_bg) = match status {
            Some(s) if !s.enabled => (
                "System Restore Disabled",
                cx.theme().danger,
                cx.theme().danger.opacity(0.15),
            ),
            Some(s) if s.requires_admin => (
                "Admin Required to List",
                cx.theme().warning,
                cx.theme().warning.opacity(0.15),
            ),
            Some(_) => (
                "Protection Active",
                cx.theme().success,
                cx.theme().success.opacity(0.15),
            ),
            None => (
                if is_elevated {
                    "Not Scanned Yet"
                } else {
                    "Click Refresh (Admin) to List"
                },
                cx.theme().muted_foreground,
                cx.theme().secondary,
            ),
        };
        let freq_note = status
            .and_then(|s| s.frequency_minutes)
            .map(|m| format!("OS frequency limit: 1 point / {m} min"))
            .unwrap_or_else(|| "Windows default throttle: 1 point / 24h".to_string());

        h_flex()
            .gap_3()
            .flex_wrap()
            .child(summary_card(
                "Protection Status",
                state_lbl,
                &freq_note,
                state_fg,
                state_bg,
                cx,
            ))
            .child(summary_card(
                "Restore Points",
                &total_points.to_string(),
                &format!("{altair_points} created by Altair"),
                cx.theme().accent,
                cx.theme().accent.opacity(0.15),
                cx,
            ))
            .child(summary_card(
                "Uninstall Quarantine",
                &format!("{quarantine_count} session(s)"),
                &format!("{quarantine_mb:.2} MB recoverable"),
                cx.theme().primary,
                cx.theme().primary.opacity(0.14),
                cx,
            ))
    };

    let create_card = v_flex()
        .p_4()
        .gap_2p5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(state.t("recovery-create-title")),
                )
                .when(!is_elevated, |h| {
                    h.child(badge_pill(
                        "Requests UAC",
                        cx.theme().warning,
                        cx.theme().warning.opacity(0.15),
                    ))
                }),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Creates a native Windows System Restore Point via srclient.dll (SRSetRestorePointW) with zero shell interpolation. Tip: run before major updates, driver changes, or batch uninstalls."),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    div().flex_1().child(
                        Input::new(&app_root.restore_point_desc_input)
                            .cleanable(true)
                            .small(),
                    ),
                )
                .child(
                    Button::new("rec-create-btn")
                        .primary()
                        .small()
                        .icon(IconName::ShieldCheck)
                        .loading(state.creating_restore_point)
                        .disabled(state.creating_restore_point)
                        .label(state.t("recovery-create-cta"))
                        .on_click(move |_, _, cx| {
                            v_create.update(cx, |app, cx| {
                                app.create_named_restore_point(cx);
                            });
                        }),
                ),
        );

    let list_card = v_flex()
        .p_4()
        .gap_2p5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(format!("Existing System Restore Points ({total_points})")),
                )
                .when_some(status.and_then(|s| s.error.as_deref()), |h, err| {
                    let short: String = err.chars().take(72).collect();
                    h.child(badge_pill(
                        &short,
                        cx.theme().warning,
                        cx.theme().warning.opacity(0.14),
                    ))
                }),
        )
        .child(if points.is_empty() {
            let (title, desc) = match status {
                Some(s) if s.requires_admin => (
                    "Administrator permission needed",
                    "Click 'Refresh (Admin)' above to inspect Windows System Restore Points through altair-elevator.exe.",
                ),
                Some(s) if !s.enabled => (
                    "Windows System Restore is disabled",
                    "Click 'System Protection…' to enable System Restore on your Windows drive and allocate disk space.",
                ),
                Some(_) => (
                    "No restore points found",
                    "Create a manual restore point above before making large package or system changes.",
                ),
                None => (
                    "Load your Windows Restore Points",
                    "Click 'Refresh' (or 'Refresh (Admin)' if not elevated) to view, create, or remove Windows System Restore Points.",
                ),
            };
            EmptyState::new("rec-empty-points", IconName::ShieldCheck, title, desc)
                .variant(EmptyStateVariant::Compact)
                .tone(EmptyStateTone::Neutral)
                .reduced_motion(state.effective_reduced_motion())
                .render(cx)
                .into_any_element()
        } else {
            v_flex()
                .gap_2()
                .children(points.iter().map(|rp| {
                    let seq = rp.sequence_number;
                    let is_confirming = state.confirm_delete_rp == Some(seq);
                    let is_deleting = state.deleting_restore_point == Some(seq);
                    let v_ask = view.clone();
                    let v_cancel = view.clone();
                    let v_del = view.clone();
                    let v_wiz = view.clone();
                    h_flex()
                        .id(SharedString::from(format!("rp-row-{seq}")))
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(cx.theme().secondary.opacity(0.55))
                        .border_1()
                        .border_color(if rp.is_altair() {
                            cx.theme().accent.opacity(0.45)
                        } else {
                            cx.theme().border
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
                                            &format!("#{seq}"),
                                            cx.theme().muted_foreground,
                                            cx.theme().popover,
                                        ))
                                        .child(badge_pill(
                                            rp.type_label(),
                                            cx.theme().accent,
                                            cx.theme().accent.opacity(0.14),
                                        ))
                                        .when(rp.is_altair(), |h| {
                                            h.child(badge_pill(
                                                "Altair",
                                                cx.theme().success,
                                                cx.theme().success.opacity(0.15),
                                            ))
                                        })
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(rp.description.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if rp.creation_time.is_empty() {
                                            "Timestamp unavailable".to_string()
                                        } else {
                                            format!("Created: {}", rp.creation_time)
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .flex_shrink_0()
                                .child(
                                    Button::new(SharedString::from(format!("rp-wiz-{seq}")))
                                        .outline()
                                        .xsmall()
                                        .label("Restore…")
                                        .tooltip("Open Microsoft System Restore wizard (rstrui.exe) to safely roll back to this point")
                                        .on_click(move |_, _, cx| {
                                            v_wiz.update(cx, |app, cx| {
                                                app.open_rstrui_wizard(cx);
                                            });
                                        }),
                                )
                                .when(!is_confirming, |h| {
                                    h.child(
                                        Button::new(SharedString::from(format!("rp-ask-{seq}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Trash)
                                            .disabled(is_deleting)
                                            .tooltip("Delete this restore point via SRRemoveRestorePoint")
                                            .on_click(move |_, _, cx| {
                                                v_ask.update(cx, |app, cx| {
                                                    app.state.confirm_delete_rp = Some(seq);
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                })
                                .when(is_confirming, |h| {
                                    h.child(
                                        Button::new(SharedString::from(format!("rp-yes-{seq}")))
                                            .danger()
                                            .xsmall()
                                            .loading(is_deleting)
                                            .label("Confirm Delete")
                                            .on_click(move |_, _, cx| {
                                                v_del.update(cx, |app, cx| {
                                                    app.delete_restore_point_seq(seq, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("rp-no-{seq}")))
                                            .outline()
                                            .xsmall()
                                            .label("Cancel")
                                            .on_click(move |_, _, cx| {
                                                v_cancel.update(cx, |app, cx| {
                                                    app.state.confirm_delete_rp = None;
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                }),
                        )
                }))
                .into_any_element()
        });

    let quarantine_footer = h_flex()
        .justify_between()
        .items_center()
        .flex_wrap()
        .gap_3()
        .p_4()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .gap_2p5()
                .items_center()
                .child(Icon::new(IconName::Archive).small())
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child("Uninstall Quarantine & .reg Backups"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{quarantine_count} session(s) stored ({quarantine_mb:.2} MB) — restore deleted leftover files or open .reg registry exports."
                                )),
                        ),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("rec-audit-pf")
                        .outline()
                        .small()
                        .icon(IconName::ScanSearch)
                        .label("Audit Program Files")
                        .on_click(move |_, _, cx| {
                            v_audit.update(cx, |app, cx| {
                                app.state.screen = crate::state::Screen::Library;
                                app.scan_program_files_orphans_now(cx);
                            });
                        }),
                )
                .child(
                    Button::new("rec-open-bkp")
                        .primary()
                        .small()
                        .icon(IconName::FolderOpen)
                        .label("Open Quarantine Manager")
                        .on_click(move |_, _, cx| {
                            v_open_q.update(cx, |app, cx| {
                                app.state.settings_tab = SettingsTab::Backup;
                                app.refresh_uninstall_backup_sessions(cx);
                                app.navigate(crate::state::Screen::Settings, cx);
                            });
                        }),
                ),
        );

    let preflight_warning = altair_pm::uninstaller::check_restore_point_preflight(status).warning;
    let body = v_flex()
        .gap_4()
        .w_full()
        .pb_6()
        .child(protection_card)
        .when_some(preflight_warning, |col, warn_msg| {
            col.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .px_3()
                    .py_2()
                    .rounded(px(10.0))
                    .bg(Hsla::from(rgb(0xD9_77_06)).opacity(0.10))
                    .border_1()
                    .border_color(Hsla::from(rgb(0xD9_77_06)).opacity(0.35))
                    .child(
                        Icon::new(IconName::TriangleAlert)
                            .small()
                            .text_color(Hsla::from(rgb(0xD9_77_06))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(warn_msg),
                    ),
            )
        })
        .child(create_card)
        .child(list_card)
        .child(quarantine_footer);

    sticky_page_viewport(header, body, cx)
}

fn summary_card(label: &str, value: &str, detail: &str, fg: Hsla, bg: Hsla, cx: &App) -> Div {
    v_flex()
        .flex_1()
        .min_w(px(190.0))
        .p_3p5()
        .gap_1()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(cx.theme().muted_foreground)
                .child(label.to_string()),
        )
        .child(badge_pill(value, fg, bg))
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(detail.to_string()),
        )
}
