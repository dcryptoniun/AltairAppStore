use super::risk_colors;
use crate::app::AltairApp;
use crate::components::{EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill};
use crate::state::DebloatRiskFilter;
use altair_core::{RiskLevel, TweakState};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_tweaks_tab(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    privacy_ai_tab: bool,
    cx: &App,
) -> Div {
    let deb = &app_root.state.debloat;
    let Some(scan) = deb.scan.as_ref() else {
        return v_flex().w_full().child(
            EmptyState::new(
                "deb-tw-empty",
                IconName::Wrench,
                "Scan required",
                "Click Scan System above to read current Windows tweak states.",
            )
            .tone(EmptyStateTone::Neutral)
            .variant(EmptyStateVariant::Compact)
            .reduced_motion(app_root.state.effective_reduced_motion())
            .render(cx),
        );
    };

    let risk_chips = [
        (DebloatRiskFilter::All, "All Risk Tiers"),
        (DebloatRiskFilter::Safe, "Safe"),
        (DebloatRiskFilter::Moderate, "Moderate"),
        (DebloatRiskFilter::Advanced, "Advanced"),
    ];

    let toolbar = h_flex()
        .w_full()
        .gap_1p5()
        .flex_wrap()
        .items_center()
        .children(risk_chips.into_iter().map(|(rf, lbl)| {
            let active = deb.risk_filter == rf;
            let v_r = view.clone();
            Button::new(SharedString::from(format!(
                "deb-rf-{privacy_ai_tab}-{rf:?}"
            )))
            .xsmall()
            .map(|b| if active { b.primary() } else { b.outline() })
            .label(lbl)
            .on_click(move |_, _, cx| {
                v_r.update(cx, |app, cx| {
                    app.state.debloat.risk_filter = rf;
                    cx.notify();
                });
            })
        }));

    let q = deb.search_query.trim().to_ascii_lowercase();
    let items: Vec<_> = scan
        .tweaks
        .iter()
        .filter(|t| t.def.category.is_privacy_ai_tab() == privacy_ai_tab)
        .filter(|t| match deb.risk_filter {
            DebloatRiskFilter::All => true,
            DebloatRiskFilter::Safe => t.def.risk == RiskLevel::Safe,
            DebloatRiskFilter::Moderate => t.def.risk == RiskLevel::Moderate,
            DebloatRiskFilter::Advanced => t.def.risk == RiskLevel::Advanced,
        })
        .filter(|t| {
            q.is_empty()
                || t.def.title.to_ascii_lowercase().contains(&q)
                || t.def.summary.to_ascii_lowercase().contains(&q)
                || t.def.id.to_ascii_lowercase().contains(&q)
                || t.def
                    .actions
                    .iter()
                    .any(|a| a.display_target().to_ascii_lowercase().contains(&q))
        })
        .collect();

    if items.is_empty() {
        return v_flex().w_full().gap_3().child(toolbar).child(
            EmptyState::new(
                "deb-tw-none",
                IconName::Search,
                "No matching tweaks",
                "Try clearing your search query or selecting a broader risk filter.",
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
        .children(items.into_iter().map(|t| {
            let id = t.def.id.clone();
            let expanded = deb.expanded_tweak_ids.contains(&id);
            let staged_target = deb.staged_tweaks.get(&id).copied();
            let effective_checked = staged_target.unwrap_or_else(|| t.state.is_applied());
            let editable = t.state.is_editable();
            let (rfg, rbg) = risk_colors(t.def.risk, cx);

            let (state_fg, state_bg): (Hsla, Hsla) = match &t.state {
                TweakState::Applied => (
                    rgb(0x16_A3_4A).into(),
                    Hsla::from(rgb(0x16_A3_4A)).opacity(0.14),
                ),
                TweakState::Partial => (
                    rgb(0xD9_77_06).into(),
                    Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
                ),
                TweakState::ManagedByPolicy => (cx.theme().danger, cx.theme().danger.opacity(0.14)),
                _ => (cx.theme().muted_foreground, cx.theme().secondary),
            };

            let v_exp = view.clone();
            let v_sw = view.clone();
            let id_exp = id.clone();
            let id_sw = id.clone();

            v_flex()
                .w_full()
                .gap_2()
                .p_3()
                .rounded(px(10.0))
                .bg(if staged_target.is_some() {
                    cx.theme().primary.opacity(0.08)
                } else {
                    cx.theme().secondary.opacity(0.28)
                })
                .border_1()
                .border_color(if staged_target.is_some() {
                    cx.theme().primary.opacity(0.42)
                } else {
                    cx.theme().border
                })
                .when(!editable, |this| this.opacity(0.68))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_start()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(t.def.title.clone()),
                                        )
                                        .child(badge_pill(t.def.risk.label(), rfg, rbg))
                                        .child(badge_pill(t.state.label(), state_fg, state_bg))
                                        .when(staged_target.is_some(), |this| {
                                            this.child(badge_pill(
                                                if effective_checked {
                                                    "Staged: Enable"
                                                } else {
                                                    "Staged: Revert"
                                                },
                                                cx.theme().primary,
                                                cx.theme().primary.opacity(0.16),
                                            ))
                                        })
                                        .child(badge_pill(
                                            t.def.scope.label(),
                                            cx.theme().muted_foreground,
                                            cx.theme().secondary,
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(t.def.summary.clone()),
                                )
                                .when(!t.def.warnings.is_empty(), |this| {
                                    this.child(h_flex().gap_1p5().flex_wrap().children(
                                        t.def.warnings.iter().map(|w| {
                                            h_flex()
                                                .gap_1()
                                                .items_center()
                                                .child(
                                                    Icon::new(IconName::TriangleAlert)
                                                        .xsmall()
                                                        .text_color(rgb(0xD9_77_06)),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(0xD9_77_06))
                                                        .child(w.label()),
                                                )
                                        }),
                                    ))
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    Button::new(SharedString::from(format!("deb-texp-{id}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(if expanded {
                                            IconName::ChevronDown
                                        } else {
                                            IconName::ChevronRight
                                        })
                                        .label("Details")
                                        .on_click(move |_, _, cx| {
                                            let key = id_exp.clone();
                                            v_exp.update(cx, |app, cx| {
                                                if !app
                                                    .state
                                                    .debloat
                                                    .expanded_tweak_ids
                                                    .remove(&key)
                                                {
                                                    app.state
                                                        .debloat
                                                        .expanded_tweak_ids
                                                        .insert(key);
                                                }
                                                cx.notify();
                                            });
                                        }),
                                )
                                .when(editable, |this| {
                                    this.child(
                                        Switch::new(SharedString::from(format!("deb-tsw-{id}")))
                                            .checked(effective_checked)
                                            .on_click(move |checked, _, cx| {
                                                let val = *checked;
                                                let key = id_sw.clone();
                                                v_sw.update(cx, |app, cx| {
                                                    app.toggle_staged_debloat_tweak(key, val, cx);
                                                });
                                            }),
                                    )
                                }),
                        ),
                )
                .when(expanded, |this| {
                    this.child(
                        v_flex()
                            .gap_1p5()
                            .pt_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("What might break: {}", t.def.what_may_break)),
                            )
                            .children(t.def.actions.iter().enumerate().map(|(i, act)| {
                                let cur = t
                                    .current_values
                                    .get(i)
                                    .map(|(_, v)| v.as_str())
                                    .unwrap_or("—");
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("• {}  [current: {cur}]", act.display_target()))
                            }))
                            .when_some(t.def.docs_url.clone(), |d, url| {
                                d.child(
                                    Button::new(SharedString::from(format!("deb-tdoc-{id}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ExternalLink)
                                        .label("Microsoft Documentation")
                                        .on_click(move |_, _, cx| {
                                            if let Some(safe) =
                                                crate::media::validate_external_open_url(&url)
                                            {
                                                cx.open_url(&safe);
                                            }
                                        }),
                                )
                            }),
                    )
                })
        }));

    v_flex().w_full().gap_3().child(toolbar).child(list)
}
