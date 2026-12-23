use super::risk_colors;
use crate::app::AltairApp;
use crate::components::{EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill};
use crate::state::DebloatAppFilter;
use altair_core::AppClassification;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_apps(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let deb = &app_root.state.debloat;
    let Some(scan) = deb.scan.as_ref() else {
        return v_flex().w_full().child(
            EmptyState::new(
                "deb-apps-empty",
                IconName::Package,
                "No scan data yet",
                "Click Scan System above to inspect installed Microsoft Store & inbox AppX packages.",
            )
            .tone(EmptyStateTone::Neutral)
            .variant(EmptyStateVariant::Compact)
            .reduced_motion(app_root.state.effective_reduced_motion())
            .render(cx),
        );
    };

    let v_scope = view.clone();
    let filter_chips = [
        (DebloatAppFilter::BloatOnly, "Bloatware Candidates"),
        (DebloatAppFilter::Optional, "Optional Choices"),
        (DebloatAppFilter::GamingXbox, "Gaming / Xbox"),
        (DebloatAppFilter::Protected, "Protected System"),
        (DebloatAppFilter::All, "All Packages"),
    ];

    let toolbar = h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .flex_wrap()
        .gap_2()
        .child(
            h_flex()
                .gap_1p5()
                .flex_wrap()
                .children(filter_chips.into_iter().map(|(f, lbl)| {
                    let active = deb.app_filter == f;
                    let v_f = view.clone();
                    Button::new(SharedString::from(format!("deb-af-{f:?}")))
                        .xsmall()
                        .map(|b| if active { b.primary() } else { b.outline() })
                        .label(lbl)
                        .on_click(move |_, _, cx| {
                            v_f.update(cx, |app, cx| {
                                app.state.debloat.app_filter = f;
                                cx.notify();
                            });
                        })
                })),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Remove for All Users + Deprovision (Admin)"),
                )
                .child(
                    Switch::new("deb-app-all-users")
                        .checked(deb.remove_all_users)
                        .on_click(move |checked, _, cx| {
                            let val = *checked;
                            v_scope.update(cx, |app, cx| {
                                app.state.debloat.remove_all_users = val;
                                cx.notify();
                            });
                        }),
                ),
        );

    let q = deb.search_query.trim().to_ascii_lowercase();
    let filtered: Vec<_> = scan
        .appx_apps
        .iter()
        .filter(|app| match deb.app_filter {
            DebloatAppFilter::BloatOnly => {
                app.classification == AppClassification::BloatCandidate && !app.is_protected
            }
            DebloatAppFilter::Optional => {
                app.classification == AppClassification::OptionalChoice && !app.is_protected
            }
            DebloatAppFilter::GamingXbox => {
                app.classification == AppClassification::GamingXbox && !app.is_protected
            }
            DebloatAppFilter::Protected => app.is_protected,
            DebloatAppFilter::All => true,
        })
        .filter(|app| {
            q.is_empty()
                || app.display_name.to_ascii_lowercase().contains(&q)
                || app.package.name.to_ascii_lowercase().contains(&q)
                || app.publisher_label.to_ascii_lowercase().contains(&q)
                || app.summary.to_ascii_lowercase().contains(&q)
        })
        .collect();

    if filtered.is_empty() {
        return v_flex()
            .w_full()
            .gap_3()
            .child(toolbar)
            .child(
                EmptyState::new(
                    "deb-apps-none",
                    IconName::CircleCheck,
                    if q.is_empty() {
                        "Nothing in this category"
                    } else {
                        "No matching packages"
                    },
                    if scan.appx_apps.is_empty() {
                        "AppX enumeration returned no packages (normal on non-Windows preview)."
                    } else if !q.is_empty() {
                        "Try clearing your search query or switching package filter chips."
                    } else {
                        "No installed packages match the selected filter — your system looks clean here."
                    },
                )
                .tone(EmptyStateTone::Success)
                .variant(EmptyStateVariant::Compact)
                .reduced_motion(app_root.state.effective_reduced_motion())
                .render(cx),
            );
    }

    let rows =
        v_flex()
            .w_full()
            .gap_2()
            .children(filtered.into_iter().map(|app| {
                let full = app.package.package_full_name.clone();
                let staged = deb.staged_appx_full_names.contains(&full);
                let (rfg, rbg) = risk_colors(app.risk, cx);
                let v_tog = view.clone();
                let reinstall_action = (app.reinstall_winget_id.is_some()
                    || app.reinstall_msstore_id.is_some())
                .then(|| {
                    let label = app
                        .reinstall_winget_id
                        .as_ref()
                        .map(|w| format!("Reinstall: {w}"))
                        .or_else(|| {
                            app.reinstall_msstore_id
                                .as_ref()
                                .map(|m| format!("Reinstall: Store {m}"))
                        })
                        .unwrap_or_else(|| "Reinstall".to_string());
                    (
                        label,
                        app.display_name.clone(),
                        app.reinstall_winget_id.clone(),
                        app.reinstall_msstore_id.clone(),
                        view.clone(),
                    )
                });

                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(10.0))
                    .bg(if staged {
                        cx.theme().danger.opacity(0.08)
                    } else {
                        cx.theme().secondary.opacity(0.28)
                    })
                    .border_1()
                    .border_color(if staged {
                        cx.theme().danger.opacity(0.35)
                    } else {
                        cx.theme().border
                    })
                    .when(app.is_protected, |this| this.opacity(0.65))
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
                                            .child(app.display_name.clone()),
                                    )
                                    .child(badge_pill(
                                        app.classification.label(),
                                        if app.is_protected {
                                            cx.theme().muted_foreground
                                        } else {
                                            rfg
                                        },
                                        if app.is_protected {
                                            cx.theme().secondary
                                        } else {
                                            rbg
                                        },
                                    ))
                                    .when(!app.package.version.is_empty(), |this| {
                                        this.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!("v{}", app.package.version)),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(app.summary.clone()),
                            )
                            .when_some(
                                reinstall_action,
                                |this, (lbl, display_name, winget_id, msstore_id, v_re)| {
                                    this.child(
                                        h_flex().child(
                                            Button::new(SharedString::from(format!(
                                                "deb-app-reinstall-{}",
                                                app.package.name
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::RotateCcw)
                                            .label(lbl)
                                            .on_click(move |_, _, cx| {
                                                let dn = display_name.clone();
                                                let wg = winget_id.clone();
                                                let ms = msstore_id.clone();
                                                v_re.update(cx, |app, cx| {
                                                    app.reinstall_debloat_app(dn, wg, ms, cx);
                                                });
                                            }),
                                        ),
                                    )
                                },
                            ),
                    )
                    .child(if app.is_protected {
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(
                                Icon::new(IconName::ShieldCheck)
                                    .small()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Protected"),
                            )
                            .into_any_element()
                    } else {
                        Button::new(SharedString::from(format!(
                            "deb-app-rm-{}",
                            app.package.name
                        )))
                        .small()
                        .map(|b| if staged { b.danger() } else { b.outline() })
                        .icon(if staged {
                            IconName::Check
                        } else {
                            IconName::Trash
                        })
                        .label(if staged {
                            "Staged for Removal"
                        } else {
                            "Remove"
                        })
                        .on_click(move |_, _, cx| {
                            let f = full.clone();
                            v_tog.update(cx, |app, cx| {
                                app.toggle_staged_debloat_app(f, cx);
                            });
                        })
                        .into_any_element()
                    })
            }));

    v_flex().w_full().gap_3().child(toolbar).child(rows)
}
