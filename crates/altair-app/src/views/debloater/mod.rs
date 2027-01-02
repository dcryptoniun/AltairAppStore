mod apps;
mod modals;
mod overview;
mod snapshots;
mod tweaks;

use crate::app::AltairApp;
use crate::components::{badge_pill, sticky_page};
use crate::state::DebloaterTab;
use altair_core::RiskLevel;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Returns consistent `(fg, bg)` colors for Altair's 3-tier safety risk badges.
pub(super) fn risk_colors(risk: RiskLevel, cx: &App) -> (Hsla, Hsla) {
    match risk {
        RiskLevel::Safe => (
            rgb(0x16_A3_4A).into(),
            Hsla::from(rgb(0x16_A3_4A)).opacity(0.14),
        ),
        RiskLevel::Moderate => (
            rgb(0xD9_77_06).into(),
            Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
        ),
        RiskLevel::Advanced => (cx.theme().danger, cx.theme().danger.opacity(0.14)),
    }
}

/// Dedicated Windows 10/11 Debloater & Privacy Optimizer screen.
pub fn render_debloater(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let deb = &state.debloat;
    let staged_count = deb.staged_count();
    let drift_count = deb.drift_items.len();

    let v_refresh = view.clone();
    let v_import = view.clone();
    let v_export = view.clone();
    let v_restart = view.clone();
    let v_dismiss_exp = view.clone();
    let v_discard = view.clone();
    let v_preview = view.clone();
    let v_prot = view.clone();

    let env_os = deb
        .scan
        .as_ref()
        .map(|s| s.env.os_summary())
        .unwrap_or_else(|| "Windows".to_string());
    let mdm_managed = deb
        .scan
        .as_ref()
        .is_some_and(|s| s.env.is_mdm_or_domain_managed);
    let restore_disabled = deb
        .scan
        .as_ref()
        .is_some_and(|s| !s.env.system_restore_enabled);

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
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("debloat-title")),
                                )
                                .child(badge_pill(
                                    &env_os,
                                    cx.theme().muted_foreground,
                                    cx.theme().secondary,
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(state.t("debloat-subtitle")),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("deb-import")
                                .outline()
                                .small()
                                .icon(IconName::Upload)
                                .label("Import Profile")
                                .tooltip("Load altair-debloat-profile.toml from your backup folder into Diff Preview")
                                .on_click(move |_, _, cx| {
                                    v_import.update(cx, |app, cx| app.import_debloat_profile(cx));
                                }),
                        )
                        .child(
                            Button::new("deb-export")
                                .outline()
                                .small()
                                .icon(IconName::Download)
                                .label("Export Profile")
                                .tooltip("Save applied tweaks to a portable .toml profile")
                                .on_click(move |_, _, cx| {
                                    v_export.update(cx, |app, cx| app.export_debloat_profile(cx));
                                }),
                        )
                        .child(
                            Button::new("deb-scan")
                                .primary()
                                .small()
                                .icon(IconName::RefreshCw)
                                .loading(deb.scanning)
                                .disabled(deb.scanning)
                                .label(if deb.scan.is_none() {
                                    "Scan System"
                                } else {
                                    "Rescan"
                                })
                                .on_click(move |_, _, cx| {
                                    v_refresh.update(cx, |app, cx| app.refresh_debloat_scan(cx));
                                }),
                        ),
                ),
        )
        .when(mdm_managed, |this| {
            this.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .p_2p5()
                    .rounded(px(10.0))
                    .bg(Hsla::from(rgb(0xD9_77_06)).opacity(0.12))
                    .border_1()
                    .border_color(Hsla::from(rgb(0xD9_77_06)).opacity(0.35))
                    .items_center()
                    .child(Icon::new(IconName::TriangleAlert).small().text_color(rgb(0xD9_77_06)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child("Domain / Intune MDM detected — enterprise policy tweaks are locked to prevent conflicts with IT policies."),
                    ),
            )
        })
        .when(restore_disabled && cfg!(windows), |this| {
            this.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .gap_2()
                    .p_2p5()
                    .rounded(px(10.0))
                    .bg(cx.theme().danger.opacity(0.10))
                    .border_1()
                    .border_color(cx.theme().danger.opacity(0.30))
                    .items_center()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(Icon::new(IconName::ShieldCheck).small().text_color(cx.theme().danger))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child("System Restore is disabled on this PC. Altair still saves .reg snapshots, or you can enable System Protection."),
                            ),
                    )
                    .child(
                        Button::new("deb-open-sysprot")
                            .outline()
                            .xsmall()
                            .label("System Protection…")
                            .on_click(move |_, _, cx| {
                                v_prot.update(cx, |app, cx| app.open_system_protection(cx));
                            }),
                    ),
            )
        })
        .when(deb.explorer_restart_needed, |this| {
            this.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .gap_2()
                    .p_2p5()
                    .rounded(px(10.0))
                    .bg(cx.theme().primary.opacity(0.10))
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.30))
                    .items_center()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(Icon::new(IconName::Info).small().text_color(cx.theme().primary))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child("Restart Windows Explorer to immediately apply taskbar, Start, or context-menu changes."),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(
                                Button::new("deb-restart-exp-dismiss")
                                    .ghost()
                                    .xsmall()
                                    .label("Later")
                                    .on_click(move |_, _, cx| {
                                        v_dismiss_exp.update(cx, |app, cx| {
                                            app.state.debloat.explorer_restart_needed = false;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("deb-restart-exp-now")
                                    .primary()
                                    .xsmall()
                                    .icon(IconName::RotateCcw)
                                    .label("Restart Explorer")
                                    .on_click(move |_, _, cx| {
                                        v_restart.update(cx, |app, cx| app.restart_explorer_now(cx));
                                    }),
                            ),
                    ),
            )
        });

    let tab_bar = h_flex()
        .w_full()
        .gap_1p5()
        .flex_wrap()
        .border_b_1()
        .border_color(cx.theme().border)
        .pb_2()
        .children(DebloaterTab::all().into_iter().map(|tab| {
            let active = deb.active_tab == tab;
            let v_tab = view.clone();
            let lbl = match tab {
                DebloaterTab::Overview if drift_count > 0 => {
                    format!("{} ({drift_count} drift)", tab.label())
                }
                DebloaterTab::Snapshots if !deb.snapshots.is_empty() => {
                    format!("{} ({})", tab.label(), deb.snapshots.len())
                }
                _ => tab.label().to_string(),
            };
            Button::new(SharedString::from(format!("deb-tab-{tab:?}")))
                .small()
                .map(|b| if active { b.primary() } else { b.ghost() })
                .label(lbl)
                .on_click(move |_, _, cx| {
                    v_tab.update(cx, |app, cx| {
                        app.state.debloat.active_tab = tab;
                        cx.notify();
                    });
                })
        }));

    let show_search = matches!(
        deb.active_tab,
        DebloaterTab::Apps | DebloaterTab::PrivacyAi | DebloaterTab::SystemUi
    );
    let search_bar = show_search.then(|| {
        div().w_full().max_w(px(420.0)).child(
            Input::new(&app_root.debloat_search_input)
                .small()
                .cleanable(true)
                .prefix(Icon::new(IconName::Search).small()),
        )
    });

    let body = match deb.active_tab {
        DebloaterTab::Overview => overview::render_overview(app_root, view.clone(), cx),
        DebloaterTab::Apps => apps::render_apps(app_root, view.clone(), cx),
        DebloaterTab::PrivacyAi => tweaks::render_tweaks_tab(app_root, view.clone(), true, cx),
        DebloaterTab::SystemUi => tweaks::render_tweaks_tab(app_root, view.clone(), false, cx),
        DebloaterTab::Snapshots => snapshots::render_snapshots(app_root, view.clone(), cx),
    };

    let pending_bar = (staged_count > 0).then(|| {
        let user_tweak_count = deb
            .staged_tweaks
            .iter()
            .filter(|(id, _)| {
                deb.scan
                    .as_ref()
                    .and_then(|s| s.tweaks.iter().find(|t| &t.def.id == *id))
                    .is_some_and(|t| !t.def.scope.requires_admin())
            })
            .count();
        let admin_tweak_count = deb.staged_tweaks.len().saturating_sub(user_tweak_count);
        let app_count = deb.staged_appx_full_names.len();
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .flex_wrap()
            .gap_3()
            .p_3()
            .rounded(px(12.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().primary.opacity(0.45))
            .shadow_md()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Icon::new(IconName::ListChecks)
                            .small()
                            .text_color(cx.theme().primary),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child(format!("{staged_count} staged change(s)")),
                    )
                    .child(badge_pill(
                        &format!("{user_tweak_count} user"),
                        rgb(0x16_A3_4A).into(),
                        Hsla::from(rgb(0x16_A3_4A)).opacity(0.14),
                    ))
                    .when(admin_tweak_count > 0, |this| {
                        this.child(badge_pill(
                            &format!("{admin_tweak_count} admin"),
                            rgb(0xD9_77_06).into(),
                            Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
                        ))
                    })
                    .when(app_count > 0, |this| {
                        this.child(badge_pill(
                            &crate::components::pluralize(app_count, "app", "apps"),
                            cx.theme().primary,
                            cx.theme().primary.opacity(0.14),
                        ))
                    }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("deb-discard")
                            .ghost()
                            .small()
                            .label("Discard")
                            .on_click(move |_, _, cx| {
                                v_discard.update(cx, |app, cx| app.discard_debloat_staged(cx));
                            }),
                    )
                    .child(
                        Button::new("deb-preview-apply")
                            .primary()
                            .small()
                            .icon(IconName::Eye)
                            .loading(deb.applying)
                            .disabled(deb.applying)
                            .label("Preview Diff & Apply…")
                            .on_click(move |_, _, cx| {
                                v_preview.update(cx, |app, cx| app.open_debloat_preview(cx));
                            }),
                    ),
            )
    });

    let reduced_motion = state.settings.respect_os_reduced_motion && state.os_reduced_motion;
    let mut page = sticky_page(
        "debloater-scroll",
        reduced_motion,
        header,
        v_flex()
            .w_full()
            .gap_4()
            .child(tab_bar)
            .when_some(search_bar, |this, bar| this.child(bar))
            .child(body)
            .when_some(pending_bar, |this, bar| this.child(bar)),
        cx,
    );

    if let Some(plan) = deb.preview_plan.as_ref() {
        page = page
            .relative()
            .child(modals::render_preview_modal(plan, deb, view, cx));
    } else if deb.show_result_modal
        && let Some(report) = deb.last_report.as_ref()
    {
        page = page
            .relative()
            .child(modals::render_result_modal(report, view, cx));
    }
    page
}
