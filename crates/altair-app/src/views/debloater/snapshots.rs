use crate::app::AltairApp;
use crate::components::{EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill};
use crate::state::Screen;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_snapshots(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let deb = &app_root.state.debloat;
    let v_defaults = view.clone();
    let v_recovery = view.clone();

    let header_actions = h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .flex_wrap()
        .gap_2()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Every apply automatically captures an exact JSON manifest + double-clickable UTF-16LE .reg rollback file."),
        )
        .child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("deb-snap-rp")
                        .outline()
                        .small()
                        .icon(IconName::ShieldCheck)
                        .label("System Restore Points")
                        .on_click(move |_, _, cx| {
                            v_recovery.update(cx, |app, cx| app.navigate(Screen::Recovery, cx));
                        }),
                )
                .child(
                    Button::new("deb-snap-defaults")
                        .outline()
                        .small()
                        .icon(IconName::RotateCcw)
                        .label("Restore Windows Defaults…")
                        .on_click(move |_, _, cx| {
                            v_defaults.update(cx, |app, cx| {
                                app.stage_debloat_preset("windows-defaults", cx);
                            });
                        }),
                ),
        );

    if deb.snapshots.is_empty() {
        return v_flex()
            .w_full()
            .gap_3()
            .child(header_actions)
            .child(
                EmptyState::new(
                    "deb-snap-empty",
                    IconName::RotateCcw,
                    "No debloat snapshots yet",
                    "As soon as you apply any preset or tweak, Altair saves a full rollback point right here.",
                )
                .tone(EmptyStateTone::Neutral)
                .variant(EmptyStateVariant::Compact)
                .reduced_motion(app_root.state.effective_reduced_motion())
                .render(cx),
            );
    }

    let list = v_flex()
        .w_full()
        .gap_2()
        .children(deb.snapshots.iter().map(|snap| {
            let sid = snap.id.clone();
            let sid_del = snap.id.clone();
            let reg_path = snap.reg_backup_path.clone();
            let busy = deb.rolling_back_id.as_deref() == Some(snap.id.as_str());
            let v_rb = view.clone();
            let v_del = view.clone();

            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .p_3()
                .rounded(px(10.0))
                .bg(cx.theme().secondary.opacity(0.28))
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    v_flex()
                        .flex_1()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(snap.label.clone()),
                                )
                                .child(badge_pill(
                                    &format!("{} change(s)", snap.change_count),
                                    cx.theme().primary,
                                    cx.theme().primary.opacity(0.14),
                                ))
                                .when_some(snap.restore_point_seq, |this, seq| {
                                    this.child(badge_pill(
                                        &format!("RP #{seq}"),
                                        rgb(0x16_A3_4A).into(),
                                        Hsla::from(rgb(0x16_A3_4A)).opacity(0.14),
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{}  •  ID: {}",
                                    snap.created_at.format("%Y-%m-%d %H:%M UTC"),
                                    snap.id
                                )),
                        )
                        .when(!snap.removed_apps.is_empty(), |this| {
                            this.child(h_flex().gap_1p5().flex_wrap().pt_1().children(
                                snap.removed_apps.iter().enumerate().map(|(idx, removed)| {
                                    let can_reinstall = removed.reinstall_winget_id.is_some()
                                        || removed.reinstall_msstore_id.is_some();
                                    if can_reinstall {
                                        let v_re = view.clone();
                                        let dn = removed.display_name.clone();
                                        let wg = removed.reinstall_winget_id.clone();
                                        let ms = removed.reinstall_msstore_id.clone();
                                        Button::new(SharedString::from(format!(
                                            "deb-sreinst-{}-{idx}",
                                            snap.id
                                        )))
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::RotateCcw)
                                        .label(format!("Reinstall {}", removed.display_name))
                                        .on_click(move |_, _, cx| {
                                            let d = dn.clone();
                                            let w = wg.clone();
                                            let m = ms.clone();
                                            v_re.update(cx, |app, cx| {
                                                app.reinstall_debloat_app(d, w, m, cx);
                                            });
                                        })
                                        .into_any_element()
                                    } else {
                                        badge_pill(
                                            &format!("Removed: {}", removed.display_name),
                                            cx.theme().muted_foreground,
                                            cx.theme().secondary,
                                        )
                                        .into_any_element()
                                    }
                                }),
                            ))
                        }),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .when_some(reg_path, |this, p| {
                            let v_reg = view.clone();
                            this.child(
                                Button::new(SharedString::from(format!("deb-sreg-{}", snap.id)))
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::FolderOpen)
                                    .label(".reg Backup")
                                    .on_click(move |_, _, cx| {
                                        if let Some(parent) = p.parent() {
                                            #[cfg(windows)]
                                            {
                                                if let Err(err) =
                                                    std::process::Command::new("explorer.exe")
                                                        .arg(parent)
                                                        .spawn()
                                                {
                                                    let msg = format!(
                                                        "Could not open backup folder {}: {err}",
                                                        parent.display()
                                                    );
                                                    tracing::warn!("{msg}");
                                                    v_reg.update(cx, |app, cx| {
                                                        app.push_toast(
                                                            Some("Folder Error"),
                                                            msg,
                                                            Some(crate::toasts::ToastLevel::Error),
                                                            cx,
                                                        );
                                                    });
                                                }
                                            }
                                            #[cfg(not(windows))]
                                            let _ = (parent, &v_reg, cx);
                                        }
                                    }),
                            )
                        })
                        .child(
                            Button::new(SharedString::from(format!("deb-srb-{}", snap.id)))
                                .primary()
                                .xsmall()
                                .icon(IconName::RotateCcw)
                                .loading(busy)
                                .disabled(busy || deb.rolling_back_id.is_some())
                                .label("Undo Session")
                                .on_click(move |_, _, cx| {
                                    let id = sid.clone();
                                    v_rb.update(cx, |app, cx| {
                                        app.rollback_debloat_snapshot(id, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("deb-sdel-{}", snap.id)))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Trash)
                                .tooltip("Delete snapshot")
                                .on_click(move |_, _, cx| {
                                    let id = sid_del.clone();
                                    v_del.update(cx, |app, cx| {
                                        app.delete_debloat_snapshot(id, cx);
                                    });
                                }),
                        ),
                )
        }));

    v_flex().w_full().gap_3().child(header_actions).child(list)
}
