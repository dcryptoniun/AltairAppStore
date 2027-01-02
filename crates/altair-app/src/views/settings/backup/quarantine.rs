use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill, filter_chip_with_hint,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::{field_label, settings_section, toggle_row};

pub(super) fn render_uninstall_quarantine_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let v_ref = view.clone();
    let v_purge = view.clone();
    let v_open = view.clone();
    let v_rp = view.clone();
    let v_audit = view.clone();
    let q_dir = state.paths.quarantine_dir();
    let retention = s.uninstall_quarantine_retention_days;

    settings_section(
        "Uninstall Safety Backups & Quarantine",
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Restore quarantined leftover files, open .reg registry backups, or audit orphaned Program Files folders. Elevated deletions are batched into a single UAC prompt via altair-elevator.exe."),
            )
            .child(toggle_row(
                "uninst-rp-default",
                "Create Windows System Restore Point before batch/deep uninstall",
                s.uninstall_create_restore_point,
                Some("Uses srclient.dll (SRSetRestorePointW) natively; gracefully skips if Windows 24-hour throttling applies"),
                cx,
                move |enabled, cx| {
                    v_rp.update(cx, |app, cx| {
                        app.state.settings.uninstall_create_restore_point = enabled;
                        app.state.save_settings();
                        cx.notify();
                    });
                },
            ))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label("Quarantine auto-purge retention:", cx))
                    .children([7u32, 14, 30, 90].into_iter().map(|days| {
                        let v = view.clone();
                        let id = format!("q-ret-{days}");
                        let hint = format!("Automatically purge quarantine sessions older than {days} days");
                        filter_chip_with_hint(
                            &id,
                            &format!("{days} days"),
                            retention == days,
                            None,
                            Some(&hint),
                            cx,
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.uninstall_quarantine_retention_days = days;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            },
                        )
                    })),
            )
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("q-sess-refresh")
                            .outline()
                            .small()
                            .icon(IconName::RefreshCw)
                            .label("Refresh Sessions")
                            .on_click(move |_, _, cx| {
                                v_ref.update(cx, |app, cx| {
                                    app.refresh_uninstall_backup_sessions(cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("q-sess-purge")
                            .outline()
                            .small()
                            .icon(IconName::Trash)
                            .label("Purge Expired")
                            .on_click(move |_, _, cx| {
                                v_purge.update(cx, |app, cx| {
                                    app.purge_expired_uninstall_backups(cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("q-sess-open")
                            .outline()
                            .small()
                            .icon(IconName::FolderOpen)
                            .label("Open Quarantine Folder")
                            .on_click(move |_, _, cx| {
                                if let Err(err) = std::fs::create_dir_all(&q_dir) {
                                    let msg = format!(
                                        "Could not create quarantine folder {}: {err}",
                                        q_dir.display()
                                    );
                                    tracing::warn!("{msg}");
                                    v_open.update(cx, |app, cx| {
                                        app.push_toast(
                                            Some("Folder Error"),
                                            msg,
                                            Some(crate::toasts::ToastLevel::Error),
                                            cx,
                                        );
                                    });
                                    return;
                                }
                                cx.open_with_system(&q_dir);
                                v_open.update(cx, |_, cx| cx.notify());
                            }),
                    )
                    .child(
                        Button::new("q-audit-pf")
                            .outline()
                            .small()
                            .icon(IconName::ScanSearch)
                            .label("Audit Program Files")
                            .tooltip("Scan Program Files for empty or unreferenced orphaned folders")
                            .on_click(move |_, _, cx| {
                                v_audit.update(cx, |app, cx| {
                                    app.state.screen = crate::state::Screen::Library;
                                    app.scan_program_files_orphans_now(cx);
                                });
                            }),
                    ),
            )
            .child(if state.uninstall_backup_sessions.is_empty() {
                EmptyState::new(
                    "q-empty-sessions",
                    IconName::Archive,
                    "No uninstall quarantine sessions recorded yet",
                    "When you run Deep Leftover Cleanup, quarantined files and .reg backups appear here for 1-click restore.",
                )
                .variant(EmptyStateVariant::Compact)
                .tone(EmptyStateTone::Neutral)
                .reduced_motion(state.effective_reduced_motion())
                .render(cx)
                .into_any_element()
            } else {
                v_flex()
                    .gap_2()
                    .children(state.uninstall_backup_sessions.iter().take(12).enumerate().map(|(idx, sess)| {
                        let mb = sess.total_bytes as f64 / (1024.0 * 1024.0);
                        let sid = sess.session_id.clone();
                        let q_path = sess.quarantine_dir.clone();
                        let reg_path = sess.reg_backup_path.clone();
                        let v_res = view.clone();
                        let ts = sess.created_at.format("%Y-%m-%d %H:%M").to_string();
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .p_2p5()
                            .rounded(px(8.0))
                            .bg(cx.theme().popover)
                            .border_1()
                            .border_color(cx.theme().border)
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .truncate()
                                                    .child(sess.app_name.clone()),
                                            )
                                            .child(badge_pill(
                                                &format!(
                                                    "{} • {mb:.2} MB",
                                                    crate::components::pluralize(
                                                        sess.item_count,
                                                        "item",
                                                        "items"
                                                    )
                                                ),
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("{ts} • {sid}")),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .when_some(reg_path, |h, rp| {
                                        h.child(
                                            Button::new(SharedString::from(format!("q-reg-{idx}")))
                                                .outline()
                                                .xsmall()
                                                .label("Open .reg")
                                                .on_click(move |_, _, cx| {
                                                    cx.open_with_system(&rp);
                                                }),
                                        )
                                    })
                                    .child(
                                        Button::new(SharedString::from(format!("q-dir-{idx}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::FolderOpen)
                                            .on_click(move |_, _, cx| {
                                                cx.open_with_system(&q_path);
                                            }),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("q-restore-{idx}")))
                                            .primary()
                                            .xsmall()
                                            .label("Restore")
                                            .on_click(move |_, _, cx| {
                                                let sid = sid.clone();
                                                v_res.update(cx, |app, cx| {
                                                    app.restore_uninstall_backup_session(sid, cx);
                                                });
                                            }),
                                    ),
                            )
                    }))
                    .into_any_element()
            }),
        cx,
    )
    .into_any_element()
}
