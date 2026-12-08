use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint, sticky_page};
use crate::state::{AltairState, StartupFilter};
use altair_pm::StartupAppEntry;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Windows Startup Apps Manager view (embedded cleanly under Library or accessible directly).
pub fn render_startup_section(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> impl IntoElement {
    let needle = state.search_text.trim().to_ascii_lowercase();
    let entries: Vec<&StartupAppEntry> = state
        .startup_apps
        .iter()
        .filter(|e| {
            if !needle.is_empty() {
                let hay = format!("{} {}", e.name, e.command).to_ascii_lowercase();
                if !hay.contains(&needle) {
                    return false;
                }
            }
            match state.startup_filter {
                StartupFilter::All => true,
                StartupFilter::Enabled => e.enabled,
                StartupFilter::Disabled => !e.enabled,
                StartupFilter::Admin => e.requires_admin(),
            }
        })
        .collect();

    let v_refresh = view.clone();
    let enabled_total = state.startup_apps.iter().filter(|e| e.enabled).count();

    let header = v_flex()
        .gap_3()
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
                                .child("Windows Startup Apps"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} entry(s) shown • {enabled_total} active at Windows sign-in (HKCU/HKLM Run & Startup folders)",
                                    entries.len()
                                )),
                        ),
                )
                .child(
                    Button::new("startup-refresh")
                        .outline()
                        .small()
                        .icon(IconName::RefreshCw)
                        .label("Rescan Startup")
                        .tooltip("Re-scan Windows Registry Run keys and Startup folders")
                        .on_click(move |_, _, cx| {
                            v_refresh.update(cx, |app, cx| app.refresh_startup_apps(cx));
                        }),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .children(
                    [
                        ("All", StartupFilter::All, "Show all discovered Windows startup items"),
                        ("Enabled", StartupFilter::Enabled, "Entries currently allowed at sign-in"),
                        ("Disabled", StartupFilter::Disabled, "Entries disabled via StartupApproved"),
                        ("System / Admin", StartupFilter::Admin, "All-users HKLM or Common Startup entries"),
                    ]
                    .into_iter()
                    .map(|(lbl, filt, hint)| {
                        let v = view.clone();
                        filter_chip_with_hint(
                            &format!("st-filt-{lbl}"),
                            lbl,
                            state.startup_filter == filt,
                            None,
                            Some(hint),
                            cx,
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.startup_filter = filt;
                                    cx.notify();
                                });
                            },
                        )
                    }),
                )
                .when(!entries.is_empty(), |this| {
                    let v_sel_vis = view.clone();
                    let visible_ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
                    this.child(
                        Button::new("st-sel-visible")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Check)
                            .label("Select Visible")
                            .tooltip("Select all visible startup entries for batch enable/disable")
                            .on_click(move |_, _, cx| {
                                let ids = visible_ids.clone();
                                v_sel_vis.update(cx, |app, cx| {
                                    for id in ids {
                                        app.state.selected_startup_ids.insert(id);
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                }),
        )
        .when(!state.selected_startup_ids.is_empty(), |this| {
            let count = state.selected_startup_ids.len();
            let v_en = view.clone();
            let v_dis = view.clone();
            let v_clr = view.clone();
            this.child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .items_center()
                    .px_3()
                    .py_2()
                    .rounded(px(10.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.45))
                    .child(badge_pill(
                        &format!("{count} selected"),
                        cx.theme().primary,
                        cx.theme().primary.opacity(0.16),
                    ))
                    .child(
                        Button::new("st-sel-enable")
                            .primary()
                            .xsmall()
                            .label("Enable Selected")
                            .on_click(move |_, _, cx| {
                                v_en.update(cx, |app, cx| {
                                    app.set_selected_startup_enabled(true, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("st-sel-disable")
                            .outline()
                            .xsmall()
                            .label("Disable Selected")
                            .on_click(move |_, _, cx| {
                                v_dis.update(cx, |app, cx| {
                                    app.set_selected_startup_enabled(false, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("st-sel-clr")
                            .ghost()
                            .xsmall()
                            .label("Clear")
                            .on_click(move |_, _, cx| {
                                v_clr.update(cx, |app, cx| {
                                    app.state.selected_startup_ids.clear();
                                    cx.notify();
                                });
                            }),
                    ),
            )
        });

    let body = if entries.is_empty() {
        div()
            .p_6()
            .rounded(px(12.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child("No matching Windows startup entries detected.")
            .into_any_element()
    } else {
        v_flex()
            .gap_2()
            .w_full()
            .children(entries.into_iter().enumerate().map(|(idx, entry)| {
                let cloned = entry.clone();
                let next_enabled = !entry.enabled;
                let is_selected = state.selected_startup_ids.contains(&entry.id);
                let id_sel = entry.id.clone();
                let v_sel = view.clone();
                let v_toggle = view.clone();
                div()
                    .px_4()
                    .py_3()
                    .rounded(px(10.0))
                    .bg(if is_selected {
                        cx.theme().secondary
                    } else {
                        cx.theme().popover
                    })
                    .border_1()
                    .border_color(if is_selected {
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
                                Button::new(SharedString::from(format!("st-chk-{idx}")))
                                    .ghost()
                                    .xsmall()
                                    .icon(if is_selected {
                                        IconName::Check
                                    } else {
                                        IconName::Square
                                    })
                                    .on_click(move |_, _, cx| {
                                        let id = id_sel.clone();
                                        v_sel.update(cx, |app, cx| {
                                            if !app.state.selected_startup_ids.remove(&id) {
                                                app.state.selected_startup_ids.insert(id);
                                            }
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .items_center()
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .truncate()
                                                    .child(entry.name.clone()),
                                            )
                                            .child(badge_pill(
                                                if entry.enabled { "Enabled" } else { "Disabled" },
                                                if entry.enabled {
                                                    cx.theme().success
                                                } else {
                                                    cx.theme().muted_foreground
                                                },
                                                if entry.enabled {
                                                    cx.theme().success.opacity(0.16)
                                                } else {
                                                    cx.theme().secondary
                                                },
                                            ))
                                            .child(badge_pill(
                                                entry.location.display_label(),
                                                cx.theme().primary,
                                                cx.theme().secondary,
                                            ))
                                            .when(entry.requires_admin(), |b| {
                                                b.child(badge_pill(
                                                    "Admin Scope",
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
                                            .child(entry.command.clone()),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        Switch::new(SharedString::from(format!("st-toggle-{idx}")))
                                            .checked(entry.enabled)
                                            .tooltip(if entry.enabled {
                                                "Disable auto-start at sign-in cleanly via StartupApproved"
                                            } else {
                                                "Re-enable auto-start at Windows sign-in"
                                            })
                                            .on_click(move |checked, _, cx| {
                                                let target = cloned.clone();
                                                let desired = *checked;
                                                let _ = next_enabled;
                                                v_toggle.update(cx, |app, cx| {
                                                    app.toggle_startup_entry(target, desired, cx);
                                                });
                                            }),
                                    ),
                            ),
                    )
            }))
            .into_any_element()
    };

    sticky_page(header, body, cx)
}
