use crate::app::AltairApp;
use crate::components::badge_pill;
use altair_core::PackageSourceKind;
use altair_pm::{PackageManagerKind, ProviderHealthState};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::settings_section;

pub(super) fn render_providers_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let v_check_deps = view.clone();
    let has_pwsh7 = state
        .pm_dependencies
        .iter()
        .any(|d| d.kind == PackageManagerKind::PowerShell7 && d.installed);
    let scan_providers = &state.scan_report.providers;
    let v_scan = view.clone();
    let v_logs = view.clone();

    let health_summary =
        |entry: &altair_pm::ProviderDiagnosticEntry| -> (ProviderHealthState, Hsla, String) {
            let worst = if entry.inventory_state == ProviderHealthState::ScanFailed
                || entry.update_state == ProviderHealthState::ScanFailed
            {
                ProviderHealthState::ScanFailed
            } else if entry.inventory_state == ProviderHealthState::Unavailable {
                ProviderHealthState::Unavailable
            } else if entry.inventory_state == ProviderHealthState::Disabled {
                ProviderHealthState::Disabled
            } else if entry.update_state == ProviderHealthState::OfflineSkipped {
                ProviderHealthState::OfflineSkipped
            } else {
                entry.inventory_state
            };
            let color = match worst {
                ProviderHealthState::Ready => cx.theme().success,
                ProviderHealthState::ScanFailed => cx.theme().danger,
                ProviderHealthState::Unavailable | ProviderHealthState::OfflineSkipped => {
                    cx.theme().warning
                }
                ProviderHealthState::Disabled | ProviderHealthState::NotScanned => {
                    cx.theme().muted_foreground
                }
            };
            let detail = match &entry.error_summary {
                Some(err) => err.clone(),
                None => format!(
                    "{} packages • {} updates{}",
                    entry.inventory_count,
                    entry.update_count,
                    entry
                        .last_checked_hms
                        .as_deref()
                        .map(|t| format!(" • checked {t}"))
                        .unwrap_or_default()
                ),
            };
            (worst, color, detail)
        };

    let source_dep_kind = |source: PackageSourceKind| -> Option<PackageManagerKind> {
        match source {
            PackageSourceKind::Winget | PackageSourceKind::MsStore => {
                Some(PackageManagerKind::Winget)
            }
            PackageSourceKind::Scoop => Some(PackageManagerKind::Scoop),
            PackageSourceKind::Chocolatey => Some(PackageManagerKind::Chocolatey),
            PackageSourceKind::Npm => Some(PackageManagerKind::Node),
            PackageSourceKind::Pipx => Some(PackageManagerKind::Pipx),
            PackageSourceKind::UvTool => Some(PackageManagerKind::Uv),
            PackageSourceKind::DotNet => Some(PackageManagerKind::DotNet),
            PackageSourceKind::Cargo => Some(PackageManagerKind::Cargo),
            PackageSourceKind::Bun => Some(PackageManagerKind::Bun),
            PackageSourceKind::Pip => Some(PackageManagerKind::Pip),
            PackageSourceKind::Vcpkg => Some(PackageManagerKind::Vcpkg),
            PackageSourceKind::PowerShellGallery => Some(PackageManagerKind::WindowsPowerShell),
            PackageSourceKind::GitHub | PackageSourceKind::Unknown => None,
        }
    };

    let render_source_toggle_row = |source: PackageSourceKind, desc: &'static str| {
        let enabled = s.is_source_enabled(source);
        let dep_kind = source_dep_kind(source);
        let runtime_installed = dep_kind
            .and_then(|k| state.pm_dependencies.iter().find(|d| d.kind == k))
            .map(|d| d.installed)
            .unwrap_or(true);
        let busy_this = dep_kind.is_some_and(|k| state.installing_pm_dep == Some(k));
        let busy_any = state.installing_pm_dep.is_some();
        let effective_enabled = enabled && runtime_installed;
        let health = scan_providers
            .iter()
            .find(|e| e.source == source)
            .map(&health_summary);
        let v_src = view.clone();
        let v_inst = view.clone();
        div()
            .w_full()
            .h_full()
            .min_w_0()
            .p_3()
            .rounded(px(10.0))
            .bg(cx
                .theme()
                .secondary
                .opacity(if effective_enabled { 0.85 } else { 0.55 }))
            .border_1()
            .border_color(if effective_enabled {
                cx.theme().primary.opacity(0.32)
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
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(source.display_name()),
                                            )
                                            .when(!runtime_installed, |b| {
                                                b.child(badge_pill(
                                                    "Not Installed",
                                                    cx.theme().warning,
                                                    cx.theme().warning.opacity(0.16),
                                                ))
                                            })
                                            .when(runtime_installed, |b| {
                                                b.child(badge_pill(
                                                    if effective_enabled {
                                                        "Enabled"
                                                    } else {
                                                        "Disabled"
                                                    },
                                                    if effective_enabled {
                                                        cx.theme().success
                                                    } else {
                                                        cx.theme().muted_foreground
                                                    },
                                                    if effective_enabled {
                                                        cx.theme().success.opacity(0.16)
                                                    } else {
                                                        cx.theme().popover
                                                    },
                                                ))
                                            })
                                            .when(source.is_dev_tool(), |b| {
                                                b.child(badge_pill(
                                                    "Global CLI",
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.14),
                                                ))
                                            })
                                            .when_some(
                                                health.as_ref().filter(|_| effective_enabled),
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
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(if !runtime_installed {
                                        format!(
                                            "Install {} runtime first to enable",
                                            dep_kind.map(|k| k.short_name()).unwrap_or("runtime")
                                        )
                                    } else {
                                        match &health {
                                            Some((_, _, d)) if effective_enabled => d.clone(),
                                            _ if effective_enabled => "Ready to scan".to_string(),
                                            _ => "Disabled by user".to_string(),
                                        }
                                    }),
                            )
                            .when(!runtime_installed, |row| {
                                if let Some(k) = dep_kind {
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
                                        .tooltip(format!(
                                            "Install {} runtime so {} can be enabled",
                                            k.short_name(),
                                            source.display_name()
                                        ))
                                        .on_click(
                                            move |_, _, cx| {
                                                v_inst.update(cx, |app, cx| {
                                                    app.install_or_update_pm_dependency(
                                                        k, false, cx,
                                                    );
                                                });
                                            },
                                        ),
                                    )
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
        .map(&health_summary);

    let desktop_sources = [
        PackageSourceKind::Winget,
        PackageSourceKind::MsStore,
        PackageSourceKind::Scoop,
        PackageSourceKind::Chocolatey,
        PackageSourceKind::GitHub,
    ];
    let dev_sources = [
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
    let desktop_enabled = desktop_sources
        .iter()
        .filter(|src| s.is_source_enabled(**src))
        .count();
    let dev_enabled = dev_sources
        .iter()
        .filter(|src| s.is_source_enabled(**src))
        .count();
    let deps_detected = state.pm_dependencies.iter().filter(|d| d.installed).count();
    let deps_total = state.pm_dependencies.len();

    let summary_strip = div().grid().grid_cols(4).gap_2p5().w_full().children(
        [
            (
                "Desktop & Store",
                format!("{desktop_enabled} / {} enabled", desktop_sources.len()),
                cx.theme().primary,
            ),
            (
                "Global Dev CLIs",
                format!("{dev_enabled} / {} enabled", dev_sources.len()),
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
    );

    let sources_section = settings_section(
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
                    .child(render_source_toggle_row(
                        PackageSourceKind::Winget,
                        "Primary Windows application catalog and silent installer provider",
                    ))
                    .child(render_source_toggle_row(
                        PackageSourceKind::MsStore,
                        "Per-user Microsoft Store apps via WinGet (--source msstore, no OS frameworks)",
                    ))
                    .child(render_source_toggle_row(
                        PackageSourceKind::Scoop,
                        "Per-user portable manifests and CLI developer apps (unprivileged)",
                    ))
                    .child(render_source_toggle_row(
                        PackageSourceKind::Chocolatey,
                        "Optional system-wide Chocolatey package feed (requires Admin UAC)",
                    ))
                    .child(render_source_toggle_row(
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
                                                    .when_some(arp_entry.as_ref(), |b, (worst, hcolor, _)| {
                                                        b.child(badge_pill(
                                                            worst.label(),
                                                            *hcolor,
                                                            hcolor.opacity(0.16),
                                                        ))
                                                    }),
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
                                                    .unwrap_or_else(|| "Scans automatically".to_string()),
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
                            .child(render_source_toggle_row(
                                PackageSourceKind::Npm,
                                "Global npm CLI packages (npm ls -g / npm install -g)",
                            ))
                            .child(render_source_toggle_row(
                                PackageSourceKind::Pipx,
                                "Isolated Python CLI apps (pipx list --json / pipx upgrade)",
                            ))
                            .child(render_source_toggle_row(
                                PackageSourceKind::UvTool,
                                "Fast Python toolchains (uv tool list / uv tool upgrade)",
                            ))
                            .child(render_source_toggle_row(
                                PackageSourceKind::DotNet,
                                ".NET global CLI tools (dotnet tool list --global)",
                            ))
                            .child(render_source_toggle_row(
                                PackageSourceKind::Cargo,
                                "Rust binary crates (~/.cargo/.crates2.json / crates.io)",
                            ))
                            .child(render_source_toggle_row(
                                PackageSourceKind::PowerShellGallery,
                                "PowerShell modules (PSResourceGet / CurrentUser)",
                            ))
                            .child(render_source_toggle_row(
                                PackageSourceKind::Bun,
                                "Global Bun CLI tools (bun pm ls -g / bun add -g)",
                            ))
                            .child(render_source_toggle_row(
                                PackageSourceKind::Pip,
                                "Global Python pip (Advanced — prefer pipx or uv tool)",
                            ))
                            .child(render_source_toggle_row(
                                PackageSourceKind::Vcpkg,
                                "Classic-mode vcpkg ports (VCPKG_ROOT or custom path)",
                            )),
                    ),
            )
            .child({
                let v_save_pat = view.clone();
                let v_clear_pat = view.clone();
                let configured = state.github_token_configured;
                div()
                    .p_3()
                    .rounded(px(10.0))
                    .bg(cx.theme().secondary)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .child(Icon::new(IconName::Github).small())
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(state.t("settings-github-pat-heading")),
                                            )
                                            .child(badge_pill(
                                                if configured {
                                                    "PAT Saved (5,000 req/hr)"
                                                } else {
                                                    "Unauthenticated (60 req/hr)"
                                                },
                                                if configured {
                                                    cx.theme().success
                                                } else {
                                                    cx.theme().muted_foreground
                                                },
                                                if configured {
                                                    cx.theme().success.opacity(0.16)
                                                } else {
                                                    cx.theme().popover
                                                },
                                            ))
                                            .when(!configured, |row| {
                                                row.child(badge_pill(
                                                    "Recommended",
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.15),
                                                ))
                                            }),
                                    )
                                    .when_some(state.github_rate_limit_info.as_ref(), |row, info| {
                                        row.child(badge_pill(
                                            info,
                                            cx.theme().primary,
                                            cx.theme().primary.opacity(0.14),
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(state.t("settings-github-pat-info")),
                            )
                            .child(
                                div()
                                    .p_2p5()
                                    .rounded(px(8.0))
                                    .bg(cx.theme().popover)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("How to create a safe token: 1) Click \"Create Read-Only Token\" below -> name it (e.g. Altair) & pick an expiration -> 2) Under Repository access, select \"Public Repositories (read-only)\" (leave all account/write permissions off) -> 3) Generate token, paste it here, and click Save Token."),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(240.0))
                                            .child(Input::new(&app_root.github_pat_input).small()),
                                    )
                                    .child(
                                        Button::new("gh-pat-create-link")
                                            .outline()
                                            .small()
                                            .icon(IconName::ExternalLink)
                                            .label("Create Read-Only Token")
                                            .tooltip("Open GitHub Fine-Grained Personal Access Token generator in your browser")
                                            .on_click(|_, _, cx| {
                                                cx.open_url("https://github.com/settings/personal-access-tokens/new");
                                            }),
                                    )
                                    .child(
                                        Button::new("gh-pat-save")
                                            .primary()
                                            .small()
                                            .icon(IconName::ShieldCheck)
                                            .label(if configured {
                                                "Update Token"
                                            } else {
                                                "Save Token"
                                            })
                                            .tooltip("Store read-only GitHub PAT encrypted in Windows Credential Manager")
                                            .on_click(move |_, window, cx| {
                                                v_save_pat.update(cx, |app, cx| {
                                                    app.save_github_pat(window, cx);
                                                });
                                            }),
                                    )
                                    .when(configured, |row| {
                                        row.child(
                                            Button::new("gh-pat-clear")
                                                .danger()
                                                .outline()
                                                .small()
                                                .icon(IconName::Trash)
                                                .label("Remove Token")
                                                .tooltip("Delete saved GitHub token from Windows Credential Manager")
                                                .on_click(move |_, window, cx| {
                                                    v_clear_pat.update(cx, |app, cx| {
                                                        app.clear_github_pat(window, cx);
                                                    });
                                                }),
                                        )
                                    }),
                            ),
                    )
            }),
        cx,
    );

    let deps_rows: AnyElement = if state.pm_dependencies.is_empty() {
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(if state.checking_pm_deps {
                "Probing system package managers & toolchains..."
            } else {
                "Click 'Check Dependencies' to scan installed package managers and dev-tool CLIs."
            })
            .into_any_element()
    } else {
        div()
            .grid()
            .grid_cols(2)
            .gap_2p5()
            .w_full()
            .children(state.pm_dependencies.iter().map(|dep| {
                let kind = dep.kind;
                let installed = dep.installed;
                let busy_this = state.installing_pm_dep == Some(kind);
                let busy_any = state.installing_pm_dep.is_some();
                let v_act = view.clone();
                let v_browse = view.clone();
                let v_clear = view.clone();
                let open_dir = dep.exe_path.as_ref().map(|p| {
                    p.parent()
                        .filter(|par| !par.as_os_str().is_empty())
                        .unwrap_or(p.as_path())
                        .to_path_buf()
                });
                let custom_override = match kind {
                    PackageManagerKind::Winget => s.tool_custom_paths.winget.clone(),
                    PackageManagerKind::PowerShell7 => s.tool_custom_paths.pwsh7.clone(),
                    PackageManagerKind::WindowsPowerShell => None,
                    PackageManagerKind::Scoop => s.tool_custom_paths.scoop.clone(),
                    PackageManagerKind::Chocolatey => s.tool_custom_paths.chocolatey.clone(),
                    PackageManagerKind::Git => s.tool_custom_paths.git.clone(),
                    PackageManagerKind::Node => s.tool_custom_paths.node.clone(),
                    PackageManagerKind::Pipx => s.tool_custom_paths.pipx.clone(),
                    PackageManagerKind::Uv => s.tool_custom_paths.uv.clone(),
                    PackageManagerKind::DotNet => s.tool_custom_paths.dotnet.clone(),
                    PackageManagerKind::Cargo => s.tool_custom_paths.cargo.clone(),
                    PackageManagerKind::Bun => s.tool_custom_paths.bun.clone(),
                    PackageManagerKind::Pip => s.tool_custom_paths.pip.clone(),
                    PackageManagerKind::Vcpkg => s.tool_custom_paths.vcpkg.clone(),
                };
                let has_custom = custom_override
                    .as_deref()
                    .is_some_and(|p| !p.trim().is_empty());
                let status_lbl = if installed {
                    dep.version
                        .as_deref()
                        .map(|v| format!("Installed v{v}"))
                        .unwrap_or_else(|| "Installed".to_string())
                } else if kind.is_core_dependency() {
                    "Missing (Required)".to_string()
                } else {
                    "Not Installed".to_string()
                };
                let status_color = if installed {
                    cx.theme().success
                } else if kind.is_core_dependency() {
                    cx.theme().danger
                } else {
                    cx.theme().muted_foreground
                };
                let subtitle_text = if has_custom && dep.exe_path.is_none() {
                    format!("{} • Custom path override not runnable", dep.note)
                } else if let Some(path) = dep.exe_path.as_ref() {
                    format!("{} • {}", dep.note, path.display())
                } else {
                    dep.note.clone()
                };

                div()
                    .w_full()
                    .h_full()
                    .min_w_0()
                    .p_3()
                    .rounded(px(10.0))
                    .bg(cx.theme().secondary.opacity(0.75))
                    .border_1()
                    .border_color(if !installed && kind.is_core_dependency() {
                        cx.theme().danger.opacity(0.45)
                    } else {
                        cx.theme().border.opacity(0.75)
                    })
                    .child(
                        v_flex()
                            .h_full()
                            .justify_between()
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
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(kind.display_name()),
                                            )
                                            .child(badge_pill(
                                                &status_lbl,
                                                status_color,
                                                status_color.opacity(0.16),
                                            ))
                                            .when_some(dep.available_version.as_deref(), |b, new_ver| {
                                                b.child(badge_pill(
                                                    &format!("Update v{new_ver}"),
                                                    cx.theme().primary,
                                                    cx.theme().primary.opacity(0.16),
                                                ))
                                            })
                                            .when(kind.is_core_dependency(), |b| {
                                                b.child(badge_pill(
                                                    "Core",
                                                    cx.theme().primary,
                                                    cx.theme().primary.opacity(0.14),
                                                ))
                                            })
                                            .when(kind.is_dev_runtime(), |b| {
                                                b.child(badge_pill(
                                                    "Dev Runtime",
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.14),
                                                ))
                                            })
                                            .when(kind.is_os_builtin() && installed, |b| {
                                                let (fb_lbl, fb_color) = if has_pwsh7 {
                                                    ("Standby Fallback", cx.theme().muted_foreground)
                                                } else {
                                                    ("Active Fallback", cx.theme().warning)
                                                };
                                                b.child(badge_pill(
                                                    fb_lbl,
                                                    fb_color,
                                                    fb_color.opacity(0.16),
                                                ))
                                            })
                                            .when(has_custom, |b| {
                                                b.child(badge_pill(
                                                    "Custom Path",
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.16),
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(subtitle_text),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .pt_1()
                                    .border_t_1()
                                    .border_color(cx.theme().border.opacity(0.4))
                                    .gap_1p5()
                                    .flex_wrap()
                                    .items_center()
                                    .when_some(open_dir, |this, dir| {
                                        this.child(
                                            Button::new(SharedString::from(format!(
                                                "dep-open-{kind:?}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::FolderOpen)
                                            .label(state.t("settings-btn-open-folder"))
                                            .tooltip("Open this tool's install folder in File Explorer")
                                            .on_click(move |_, _, cx| {
                                                cx.open_with_system(&dir);
                                            }),
                                        )
                                    })
                                    .when(kind.tool_id().is_some(), |this| {
                                        this.child(
                                            Button::new(SharedString::from(format!(
                                                "dep-browse-{kind:?}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::Settings)
                                            .label("Set Path...")
                                            .tooltip("Select a custom executable/script path for this tool")
                                            .on_click(move |_, window, cx| {
                                                v_browse.update(cx, |app, cx| {
                                                    app.browse_custom_tool_path(kind, window, cx);
                                                });
                                            }),
                                        )
                                    })
                                    .when(has_custom, |this| {
                                        this.child(
                                            Button::new(SharedString::from(format!(
                                                "dep-clear-{kind:?}"
                                            )))
                                            .danger()
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .label("Clear")
                                            .tooltip("Clear custom path and restore automatic detection")
                                            .on_click(move |_, _, cx| {
                                                v_clear.update(cx, |app, cx| {
                                                    app.clear_custom_tool_path(kind, cx);
                                                });
                                            }),
                                        )
                                    })
                                    .when(
                                        !kind.is_os_builtin()
                                            && (!installed || busy_this || dep.available_version.is_some()),
                                        |this| {
                                            let avail_lbl = dep.available_version.clone();
                                            let act_tip = if let Some(new_ver) = avail_lbl {
                                                format!("Update {} to v{new_ver}", kind.short_name())
                                            } else {
                                                match (kind, installed) {
                                                    (PackageManagerKind::Winget, false) => {
                                                        "Download & install Microsoft App Installer (WinGet)".to_string()
                                                    }
                                                    (PackageManagerKind::Winget, true) => {
                                                        "Update WinGet / Microsoft.AppInstaller".to_string()
                                                    }
                                                    (PackageManagerKind::PowerShell7, false) => {
                                                        "Install PowerShell 7 (Microsoft.PowerShell) via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::PowerShell7, true) => {
                                                        "Upgrade PowerShell 7 (pwsh) via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::Scoop, false) => {
                                                        "Install Scoop via official get.scoop.sh PowerShell script".to_string()
                                                    }
                                                    (PackageManagerKind::Scoop, true) => {
                                                        "Run 'scoop update' to refresh Scoop and buckets".to_string()
                                                    }
                                                    (PackageManagerKind::Chocolatey, false) => {
                                                        "Install Chocolatey via UAC-elevated official script".to_string()
                                                    }
                                                    (PackageManagerKind::Chocolatey, true) => {
                                                        "Upgrade Chocolatey via UAC ('choco upgrade chocolatey')".to_string()
                                                    }
                                                    (PackageManagerKind::Git, false) => {
                                                        "Install Git.Git via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::Git, true) => {
                                                        "Upgrade Git for Windows".to_string()
                                                    }
                                                    (PackageManagerKind::Node, false) => {
                                                        "Install Node.js LTS & npm via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::Node, true) => {
                                                        "Upgrade Node.js LTS & npm".to_string()
                                                    }
                                                    (PackageManagerKind::Pipx, false) => {
                                                        "Install pipx via Scoop, Python pip (--user), or uv".to_string()
                                                    }
                                                    (PackageManagerKind::Pipx, true) => {
                                                        "Upgrade pipx".to_string()
                                                    }
                                                    (PackageManagerKind::Uv, false) => {
                                                        "Install uv via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::Uv, true) => {
                                                        "Upgrade uv".to_string()
                                                    }
                                                    (PackageManagerKind::DotNet, false) => {
                                                        "Install .NET SDK via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::DotNet, true) => {
                                                        "Upgrade .NET SDK".to_string()
                                                    }
                                                    (PackageManagerKind::Cargo, false) => {
                                                        "Install Rustup toolchain & Cargo via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::Cargo, true) => {
                                                        "Update Rustup toolchain & Cargo".to_string()
                                                    }
                                                    (PackageManagerKind::Bun, false) => {
                                                        "Install Bun runtime via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::Bun, true) => {
                                                        "Upgrade Bun runtime (`bun upgrade` / WinGet)".to_string()
                                                    }
                                                    (PackageManagerKind::Pip, false) => {
                                                        "Install Python 3 & pip via WinGet or Scoop".to_string()
                                                    }
                                                    (PackageManagerKind::Pip, true) => {
                                                        "Upgrade Python pip".to_string()
                                                    }
                                                    (PackageManagerKind::Vcpkg, false) => {
                                                        "Configure classic-mode vcpkg via custom path or VCPKG_ROOT".to_string()
                                                    }
                                                    _ => format!("Configure {}", kind.short_name()),
                                                }
                                            };
                                            this.child(
                                                Button::new(SharedString::from(format!(
                                                    "dep-act-{kind:?}"
                                                )))
                                                .when(kind.is_core_dependency(), |b| b.primary())
                                                .when(!kind.is_core_dependency(), |b| b.outline())
                                                .xsmall()
                                                .loading(busy_this)
                                                .disabled(busy_any)
                                                .icon(if installed {
                                                    IconName::RefreshCw
                                                } else {
                                                    IconName::Download
                                                })
                                                .label(if busy_this {
                                                    if installed { "Updating..." } else { "Installing..." }
                                                } else if installed {
                                                    "Update"
                                                } else {
                                                    "Install"
                                                })
                                                .tooltip(act_tip)
                                                .on_click(move |_, _, cx| {
                                                    v_act.update(cx, |app, cx| {
                                                        app.install_or_update_pm_dependency(
                                                            kind, installed, cx,
                                                        );
                                                    });
                                                }),
                                            )
                                        },
                                    )
                                    .when(
                                        installed && !busy_this && dep.available_version.is_none(),
                                        |this| {
                                            this.child(badge_pill(
                                                "Detected",
                                                cx.theme().success,
                                                cx.theme().success.opacity(0.12),
                                            ))
                                        },
                                    ),
                            ),
                    )
            }))
            .into_any_element()
    };

    let deps_section = settings_section(
        &state.t("settings-providers-deps-section"),
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(state.t("settings-providers-deps-subtitle")),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .child(
                                Button::new("health-recheck")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::RefreshCw)
                                    .disabled(state.scanning_inventory)
                                    .label(state.t("settings-btn-rescan-inventory"))
                                    .tooltip("Refresh inventory & live provider scan health now")
                                    .on_click(move |_, _, cx| {
                                        v_scan.update(cx, |app, cx| {
                                            app.refresh_installed_inventory(true, cx);
                                        });
                                    }),
                            )
                            .child({
                                let v_repair = view.clone();
                                Button::new("deps-repair-winget")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::RotateCcw)
                                    .loading(state.repairing_winget_sources)
                                    .label(if state.repairing_winget_sources {
                                        state.t("settings-btn-repairing")
                                    } else {
                                        state.t("settings-btn-repair-winget")
                                    })
                                    .tooltip("Reset and update WinGet package sources (requires Admin UAC)")
                                    .on_click(move |_, _, cx| {
                                        v_repair.update(cx, |app, cx| {
                                            app.repair_winget_sources(cx);
                                        });
                                    })
                            })
                            .child({
                                let v_pins = view.clone();
                                Button::new("deps-sync-pins")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::Bookmark)
                                    .loading(state.syncing_winget_pins)
                                    .label(if state.syncing_winget_pins {
                                        state.t("settings-btn-syncing")
                                    } else {
                                        state.t("settings-btn-sync-pins")
                                    })
                                    .tooltip("Import packages pinned in 'winget pin list' into Altair")
                                    .on_click(move |_, _, cx| {
                                        v_pins.update(cx, |app, cx| {
                                            app.sync_winget_pins(cx);
                                        });
                                    })
                            })
                            .child(
                                Button::new("deps-recheck")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::RefreshCw)
                                    .loading(state.checking_pm_deps)
                                    .label(if state.checking_pm_deps {
                                        state.t("settings-btn-checking")
                                    } else {
                                        state.t("settings-btn-check-deps")
                                    })
                                    .tooltip("Scan WinGet, PowerShell, Scoop, Chocolatey, Git, and dev runtimes")
                                    .on_click(move |_, _, cx| {
                                        v_check_deps.update(cx, |app, cx| {
                                            app.refresh_pm_dependencies(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("health-logs")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::ScrollText)
                                    .label(state.t("nav-logs"))
                                    .tooltip("Open persistent Activity Logs history")
                                    .on_click(move |_, _, cx| {
                                        v_logs.update(cx, |app, cx| {
                                            app.navigate(crate::state::Screen::Logs, cx);
                                        });
                                    }),
                            ),
                    ),
            )
            .child(deps_rows),
        cx,
    );

    v_flex()
        .gap_4()
        .w_full()
        .child(summary_strip)
        .child(sources_section)
        .child(deps_section)
        .into_any_element()
}
