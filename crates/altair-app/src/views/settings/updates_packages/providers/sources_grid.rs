use super::{health_summary, source_dep_kind};
use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use crate::views::settings::settings_section;
use altair_core::PackageSourceKind;
use altair_pm::{PackageManagerKind, ProviderHealthState};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_sources_section(
    state: &AltairState,
    view: Entity<AltairApp>,
    pat_card: AnyElement,
    cx: &App,
) -> AnyElement {
    let s = &state.settings;
    let scan_providers = &state.scan_report.providers;

    let render_source_card = |source: PackageSourceKind, desc: &'static str| {
        let enabled = s.is_source_enabled(source);
        let dep_kind = source_dep_kind(source);
        let dep_status = dep_kind.and_then(|k| state.pm_dependencies.iter().find(|d| d.kind == k));
        let runtime_installed = dep_status.map(|d| d.installed).unwrap_or(true);
        let runtime_ver = dep_status.and_then(|d| d.version.as_deref());
        let busy_this = dep_kind.is_some_and(|k| state.installing_pm_dep == Some(k));
        let busy_any = state.installing_pm_dep.is_some();
        let effective_enabled = enabled && runtime_installed;
        let health = scan_providers
            .iter()
            .find(|e| e.source == source)
            .map(|e| health_summary(e, cx));
        let is_scan_failed = health
            .as_ref()
            .is_some_and(|(w, _, _)| *w == ProviderHealthState::ScanFailed);
        let retrying_this = state.retrying_provider == Some(source);

        let (dot_color, status_label) = if !runtime_installed {
            (cx.theme().warning, "Not Installed".to_string())
        } else if !effective_enabled {
            (cx.theme().muted_foreground, "Disabled".to_string())
        } else if let Some((worst, col, _)) = &health {
            let lbl = match worst {
                ProviderHealthState::Ready => "Ready",
                ProviderHealthState::ScanFailed => "Scan Failed",
                ProviderHealthState::Unavailable => "Unavailable",
                ProviderHealthState::OfflineSkipped => "Offline",
                ProviderHealthState::Disabled => "Disabled",
                ProviderHealthState::NotScanned => "Pending",
            };
            (*col, lbl.to_string())
        } else {
            (cx.theme().success, "Ready".to_string())
        };

        let detail_text = if !runtime_installed {
            if dep_kind == Some(PackageManagerKind::Vcpkg) {
                "Configure via custom path or VCPKG_ROOT".to_string()
            } else {
                format!(
                    "Install {} runtime first to enable",
                    dep_kind.map(|k| k.short_name()).unwrap_or("runtime")
                )
            }
        } else {
            match &health {
                Some((_, _, d)) if effective_enabled => d.clone(),
                _ if effective_enabled => "Ready to scan".to_string(),
                _ => "Disabled by user".to_string(),
            }
        };
        let detail_tooltip = detail_text.clone();

        let v_src = view.clone();
        let v_inst = view.clone();
        let v_browse = view.clone();
        let v_retry = view.clone();

        div()
            .w_full()
            .h_full()
            .min_w_0()
            .p_3()
            .rounded(px(10.0))
            .bg(cx
                .theme()
                .secondary
                .opacity(if effective_enabled { 0.88 } else { 0.52 }))
            .border_1()
            .border_color(if is_scan_failed && effective_enabled {
                cx.theme().danger.opacity(0.45)
            } else if effective_enabled {
                cx.theme().primary.opacity(0.30)
            } else {
                cx.theme().border.opacity(0.75)
            })
            .child(
                v_flex()
                    .h_full()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_start()
                            .gap_2()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .items_center()
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .size(px(7.0))
                                                    .rounded_full()
                                                    .flex_shrink_0()
                                                    .bg(dot_color),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(source.display_name()),
                                            )
                                            .child(badge_pill(
                                                &status_label,
                                                dot_color,
                                                dot_color.opacity(0.14),
                                            ))
                                            .when_some(
                                                runtime_ver.filter(|_| runtime_installed),
                                                |b, ver| {
                                                    b.child(badge_pill(
                                                        &format!("v{ver}"),
                                                        cx.theme().muted_foreground,
                                                        cx.theme().popover,
                                                    ))
                                                },
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(desc),
                                    ),
                            )
                            .child(
                                Switch::new(SharedString::from(format!("src-sw-{source:?}")))
                                    .checked(effective_enabled)
                                    .disabled(!runtime_installed)
                                    .on_change(move |val, _, cx| {
                                        let on = *val;
                                        v_src.update(cx, |app, cx| {
                                            app.set_package_source_enabled(source, on, cx);
                                        });
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .pt_1()
                            .border_t_1()
                            .border_color(cx.theme().border.opacity(0.4))
                            .child(
                                div()
                                    .id(SharedString::from(format!("src-detail-{source:?}")))
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(if is_scan_failed && effective_enabled {
                                        cx.theme().danger
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .truncate()
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(detail_tooltip.clone()).build(window, cx)
                                    })
                                    .child(detail_text),
                            )
                            .when(is_scan_failed && effective_enabled, |row| {
                                row.child(
                                    Button::new(SharedString::from(format!(
                                        "src-retry-{source:?}"
                                    )))
                                    .outline()
                                    .xsmall()
                                    .loading(retrying_this)
                                    .icon(IconName::RefreshCw)
                                    .label("Retry")
                                    .tooltip(format!("Retry scanning {}", source.display_name()))
                                    .on_click(
                                        move |_, _, cx| {
                                            v_retry.update(cx, |app, cx| {
                                                app.retry_provider_scan(source, cx);
                                            });
                                        },
                                    ),
                                )
                            })
                            .when(!runtime_installed, |row| {
                                if let Some(k) = dep_kind {
                                    if k == PackageManagerKind::Vcpkg {
                                        row.child(
                                            Button::new(SharedString::from(format!(
                                                "src-setpath-{source:?}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::FolderOpen)
                                            .label("Set Path...")
                                            .tooltip(k.install_tooltip(false))
                                            .on_click(move |_, window, cx| {
                                                v_browse.update(cx, |app, cx| {
                                                    app.browse_custom_tool_path(k, window, cx);
                                                });
                                            }),
                                        )
                                    } else {
                                        row.child(
                                            Button::new(SharedString::from(format!(
                                                "src-inst-{source:?}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .loading(busy_this)
                                            .disabled(busy_any)
                                            .icon(IconName::Download)
                                            .label(if busy_this {
                                                "Installing..."
                                            } else {
                                                "Install"
                                            })
                                            .tooltip(k.install_tooltip(false))
                                            .on_click(move |_, _, cx| {
                                                v_inst.update(cx, |app, cx| {
                                                    app.install_or_update_pm_dependency(
                                                        k, false, cx,
                                                    );
                                                });
                                            }),
                                        )
                                    }
                                } else {
                                    row
                                }
                            }),
                    ),
            )
    };

    let arp_entry = scan_providers
        .iter()
        .find(|e| e.source == PackageSourceKind::Unknown)
        .map(|e| health_summary(e, cx));

    settings_section(
        &state.t("settings-sources-section"),
        v_flex()
            .gap_3p5()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(state.t("settings-sources-subtitle")),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_2p5()
                    .w_full()
                    .child(render_source_card(
                        PackageSourceKind::Winget,
                        "Primary Windows application catalog and silent installer provider",
                    ))
                    .child(render_source_card(
                        PackageSourceKind::MsStore,
                        "Per-user Microsoft Store apps via WinGet (--source msstore, no OS frameworks)",
                    ))
                    .child(render_source_card(
                        PackageSourceKind::Scoop,
                        "Per-user portable manifests and CLI developer apps (unprivileged)",
                    ))
                    .child(render_source_card(
                        PackageSourceKind::Chocolatey,
                        "Optional system-wide Chocolatey package feed (requires Admin UAC)",
                    ))
                    .child(render_source_card(
                        PackageSourceKind::GitHub,
                        "Release notes, portable ZIPs, and fallback update checks for linked repos",
                    ))
                    .child(
                        div()
                            .w_full()
                            .h_full()
                            .min_w_0()
                            .p_3()
                            .rounded(px(10.0))
                            .bg(cx.theme().secondary.opacity(0.75))
                            .border_1()
                            .border_color(cx.theme().border.opacity(0.75))
                            .child(
                                v_flex()
                                    .h_full()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .gap_1()
                                            .child(
                                                h_flex()
                                                    .gap_1p5()
                                                    .items_center()
                                                    .flex_wrap()
                                                    .child(
                                                        div()
                                                            .size(px(7.0))
                                                            .rounded_full()
                                                            .bg(cx.theme().primary),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_semibold()
                                                            .text_color(cx.theme().foreground)
                                                            .child("Windows Registry (ARP)"),
                                                    )
                                                    .child(badge_pill(
                                                        "Built-in",
                                                        cx.theme().primary,
                                                        cx.theme().primary.opacity(0.14),
                                                    ))
                                                    .when_some(
                                                        arp_entry.as_ref(),
                                                        |b, (worst, hcolor, _)| {
                                                            b.child(badge_pill(
                                                                worst.label(),
                                                                *hcolor,
                                                                hcolor.opacity(0.16),
                                                            ))
                                                        },
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Always-on installed software inventory from Windows Uninstall keys."),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .pt_1()
                                            .border_t_1()
                                            .border_color(cx.theme().border.opacity(0.4))
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(
                                                arp_entry
                                                    .map(|(_, _, d)| d)
                                                    .unwrap_or_else(|| {
                                                        "Scans automatically".to_string()
                                                    }),
                                            ),
                                    ),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap_2p5()
                    .pt_2p5()
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.65))
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(state.t("settings-dev-tools-heading")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(state.t("settings-dev-tools-scope-note")),
                            ),
                    )
                    .child(
                        div()
                            .grid()
                            .grid_cols(3)
                            .gap_2p5()
                            .w_full()
                            .child(render_source_card(
                                PackageSourceKind::Npm,
                                "Global npm CLI packages (npm ls -g / npm install -g)",
                            ))
                            .child(render_source_card(
                                PackageSourceKind::Pipx,
                                "Isolated Python CLI apps (pipx list --json / pipx upgrade)",
                            ))
                            .child(render_source_card(
                                PackageSourceKind::UvTool,
                                "Fast Python toolchains (uv tool list / uv tool upgrade)",
                            ))
                            .child(render_source_card(
                                PackageSourceKind::DotNet,
                                ".NET global CLI tools (dotnet tool list --global)",
                            ))
                            .child(render_source_card(
                                PackageSourceKind::Cargo,
                                "Rust binary crates (~/.cargo/.crates2.json / crates.io)",
                            ))
                            .child(render_source_card(
                                PackageSourceKind::PowerShellGallery,
                                "PowerShell modules (PSResourceGet / CurrentUser)",
                            ))
                            .child(render_source_card(
                                PackageSourceKind::Bun,
                                "Global Bun CLI tools (bun pm ls -g / bun add -g)",
                            ))
                            .child(render_source_card(
                                PackageSourceKind::Pip,
                                "Global Python pip (Advanced — prefer pipx or uv tool)",
                            ))
                            .child(render_source_card(
                                PackageSourceKind::Vcpkg,
                                "Classic-mode vcpkg ports (VCPKG_ROOT or custom path)",
                            )),
                    ),
            )
            .child(pat_card),
        cx,
    )
    .into_any_element()
}
