use super::effective_enabled_counts;
use crate::state::AltairState;
use altair_core::PackageSourceKind;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::*;

pub(super) const DESKTOP_SOURCES: [PackageSourceKind; 5] = [
    PackageSourceKind::Winget,
    PackageSourceKind::MsStore,
    PackageSourceKind::Scoop,
    PackageSourceKind::Chocolatey,
    PackageSourceKind::GitHub,
];

pub(super) const DEV_SOURCES: [PackageSourceKind; 9] = [
    PackageSourceKind::Npm,
    PackageSourceKind::Pipx,
    PackageSourceKind::UvTool,
    PackageSourceKind::DotNet,
    PackageSourceKind::Cargo,
    PackageSourceKind::PowerShellGallery,
    PackageSourceKind::Bun,
    PackageSourceKind::Pip,
    PackageSourceKind::Vcpkg,
];

pub(super) fn render_summary_strip(state: &AltairState, cx: &App) -> Div {
    let (desktop_active, desktop_missing) = effective_enabled_counts(state, &DESKTOP_SOURCES);
    let (dev_active, dev_missing) = effective_enabled_counts(state, &DEV_SOURCES);
    let deps_detected = state.pm_dependencies.iter().filter(|d| d.installed).count();
    let deps_total = state.pm_dependencies.len();

    let fmt_count = |active: usize, missing: usize, total: usize| {
        if missing > 0 {
            format!("{active} active · {missing} missing runtime")
        } else {
            format!("{active} / {total} active")
        }
    };

    div().grid().grid_cols(4).gap_2p5().w_full().children(
        [
            (
                "Desktop & Store",
                fmt_count(desktop_active, desktop_missing, DESKTOP_SOURCES.len()),
                cx.theme().primary,
            ),
            (
                "Global Dev CLIs",
                fmt_count(dev_active, dev_missing, DEV_SOURCES.len()),
                cx.theme().accent,
            ),
            (
                "Runtimes Detected",
                if deps_total == 0 {
                    "Pending scan".to_string()
                } else {
                    format!("{deps_detected} / {deps_total} ready")
                },
                if deps_total > 0 && deps_detected == deps_total {
                    cx.theme().success
                } else {
                    cx.theme().foreground
                },
            ),
            (
                "GitHub API Quota",
                if state.github_token_configured {
                    "5,000 req/hr (PAT)".to_string()
                } else {
                    "60 req/hr (Anon)".to_string()
                },
                if state.github_token_configured {
                    cx.theme().success
                } else {
                    cx.theme().warning
                },
            ),
        ]
        .into_iter()
        .map(|(label, val, color)| {
            div()
                .w_full()
                .h_full()
                .p_3()
                .rounded(px(10.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(label),
                        )
                        .child(div().text_sm().font_semibold().text_color(color).child(val)),
                )
        }),
    )
}
