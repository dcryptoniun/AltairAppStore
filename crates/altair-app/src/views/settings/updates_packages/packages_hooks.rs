use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use altair_core::{InstallScope, PackageSourceKind, TargetArch};
use altair_pm::{PackageManagerKind, ProviderHealthState};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::{field_label, settings_section, toggle_row};

pub fn render_packages_hooks_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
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

    v_flex()
        .gap_4()
        .w_full()
        .child(settings_section(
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
                                        .loading(state.scanning_inventory)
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
                                        .tooltip("Scan WinGet, PowerShell, Scoop, Chocolatey, and Git installation & versions")
                                        .on_click(move |_, _, cx| {
                                            v_check_deps.update(cx, |app, cx| {
                                                app.refresh_pm_dependencies(cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("health-logs")
                                        .ghost()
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
                .child({
                    let health_summary = |entry: &altair_pm::ProviderDiagnosticEntry| -> (ProviderHealthState, Hsla, String) {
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
                            ProviderHealthState::Unavailable
                            | ProviderHealthState::OfflineSkipped => cx.theme().warning,
                            ProviderHealthState::Disabled
                            | ProviderHealthState::NotScanned => cx.theme().muted_foreground,
                        };
                        let detail = match &entry.error_summary {
                            Some(err) => err.clone(),
                            None => format!(
                                "{} apps • {} updates{}",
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

                    let dep_rows: AnyElement = if state.pm_dependencies.is_empty() {
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if state.checking_pm_deps {
                                "Probing system package managers..."
                            } else {
                                "Click 'Check Dependencies' to scan installed package managers."
                            })
                            .into_any_element()
                    } else {
                        v_flex()
                            .gap_2()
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
                                    PackageManagerKind::Chocolatey => {
                                        s.tool_custom_paths.chocolatey.clone()
                                    }
                                    PackageManagerKind::Git => s.tool_custom_paths.git.clone(),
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

                                let matched_source = match kind {
                                    PackageManagerKind::Winget => Some(PackageSourceKind::Winget),
                                    PackageManagerKind::Scoop => Some(PackageSourceKind::Scoop),
                                    PackageManagerKind::Chocolatey => {
                                        Some(PackageSourceKind::Chocolatey)
                                    }
                                    _ => None,
                                };
                                let health_info = matched_source.and_then(|src| {
                                    scan_providers
                                        .iter()
                                        .find(|e| e.source == src)
                                        .map(&health_summary)
                                });
                                let source_toggle = match kind {
                                    PackageManagerKind::Winget => Some(("pm-winget", s.enable_winget, "Include WinGet catalog results and manage WinGet apps")),
                                    PackageManagerKind::Scoop => Some(("pm-scoop", s.enable_scoop, "Support installing and updating Scoop manifests")),
                                    PackageManagerKind::Chocolatey => Some(("pm-choco", s.enable_chocolatey, "Enable Chocolatey packages as an optional source")),
                                    _ => None,
                                };
                                let subtitle_text = match &health_info {
                                    Some((_, _, scan_detail)) => {
                                        format!("{} • {scan_detail}", dep.note)
                                    }
                                    None if has_custom && dep.exe_path.is_none() => {
                                        format!("{} • Custom path override not runnable", dep.note)
                                    }
                                    None => dep.note.clone(),
                                };

                                div()
                                    .p_3()
                                    .rounded(px(8.0))
                                    .bg(cx.theme().secondary)
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .gap_3()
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
                                                            .when_some(health_info.as_ref(), |b, (worst, hcolor, _)| {
                                                                b.child(badge_pill(
                                                                    worst.label(),
                                                                    *hcolor,
                                                                    hcolor.opacity(0.16),
                                                                ))
                                                            })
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
                                                            .child(subtitle_text),
                                                    ),
                                            )
                                            .child(
                                                h_flex()
                                                    .gap_1p5()
                                                    .items_center()
                                                    .when_some(open_dir, |this, dir| {
                                                        this.child(
                                                            Button::new(SharedString::from(format!(
                                                                "dep-open-{kind:?}"
                                                            )))
                                                            .ghost()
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
                                                            .ghost()
                                                            .xsmall()
                                                            .icon(IconName::Settings)
                                                            .label("Set Path...")
                                                            .tooltip("Select a custom executable/script path for this tool")
                                                            .on_click(move |_, window, cx| {
                                                                v_browse.update(cx, |app, cx| {
                                                                    app.browse_custom_tool_path(
                                                                        kind, window, cx,
                                                                    );
                                                                });
                                                            }),
                                                        )
                                                    })
                                                    .when(has_custom, |this| {
                                                        this.child(
                                                            Button::new(SharedString::from(format!(
                                                                "dep-clear-{kind:?}"
                                                            )))
                                                            .ghost()
                                                            .xsmall()
                                                            .icon(IconName::X)
                                                            .tooltip("Clear custom path and restore automatic detection")
                                                            .on_click(move |_, _, cx| {
                                                                v_clear.update(cx, |app, cx| {
                                                                    app.clear_custom_tool_path(
                                                                        kind, cx,
                                                                    );
                                                                });
                                                            }),
                                                        )
                                                    })
                                                    .when(!kind.is_os_builtin() && (!installed || busy_this || dep.available_version.is_some()), |this| {
                                                        let avail_lbl = dep.available_version.clone();
                                                        let act_tip = if let Some(new_ver) = avail_lbl {
                                                            format!(
                                                                "Update {} to v{new_ver}",
                                                                kind.short_name()
                                                            )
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
                                                                (PackageManagerKind::WindowsPowerShell, _) => {
                                                                    "Built-in Windows PowerShell 5.1".to_string()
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
                                                                if installed {
                                                                    "Updating..."
                                                                } else {
                                                                    "Installing..."
                                                                }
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
                                                    })
                                                    .when(installed && !busy_this && dep.available_version.is_none(), |this| {
                                                        this.child(badge_pill(
                                                            "Up to date",
                                                            cx.theme().success,
                                                            cx.theme().success.opacity(0.12),
                                                        ))
                                                    })
                                                    .when_some(source_toggle, |this, (sw_id, sw_checked, _tip)| {
                                                        let v_src = view.clone();
                                                        this.child(
                                                            Switch::new(SharedString::from(sw_id))
                                                                .checked(sw_checked)
                                                                .on_change(move |val, _, cx| {
                                                                    let enabled = *val;
                                                                    v_src.update(cx, |app, cx| {
                                                                        match kind {
                                                                            PackageManagerKind::Winget => {
                                                                                app.state.settings.enable_winget = enabled;
                                                                                app.audit_setting_change("Source: WinGet", if enabled { "Enabled" } else { "Disabled" });
                                                                            }
                                                                            PackageManagerKind::Scoop => {
                                                                                app.state.settings.enable_scoop = enabled;
                                                                                app.audit_setting_change("Source: Scoop", if enabled { "Enabled" } else { "Disabled" });
                                                                            }
                                                                            PackageManagerKind::Chocolatey => {
                                                                                app.state.settings.enable_chocolatey = enabled;
                                                                                app.audit_setting_change("Source: Chocolatey", if enabled { "Enabled" } else { "Disabled" });
                                                                            }
                                                                            _ => {}
                                                                        }
                                                                        app.state.save_settings();
                                                                        cx.notify();
                                                                    });
                                                                }),
                                                        )
                                                    }),
                                            ),
                                    )
                            }))
                            .into_any_element()
                    };

                    let arp_entry = scan_providers
                        .iter()
                        .find(|e| e.source == PackageSourceKind::Unknown)
                        .map(&health_summary);

                    v_flex()
                        .gap_2()
                        .child(dep_rows)
                        .child(
                            div()
                                .p_3()
                                .rounded(px(8.0))
                                .bg(cx.theme().secondary)
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap_3()
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_0p5()
                                                .child(
                                                    h_flex()
                                                        .gap_1p5()
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .child(state.t("settings-source-github")),
                                                        )
                                                        .child(badge_pill(
                                                            if s.enable_github_releases {
                                                                "Enabled"
                                                            } else {
                                                                "Disabled"
                                                            },
                                                            if s.enable_github_releases {
                                                                cx.theme().success
                                                            } else {
                                                                cx.theme().muted_foreground
                                                            },
                                                            if s.enable_github_releases {
                                                                cx.theme().success.opacity(0.16)
                                                            } else {
                                                                cx.theme().popover
                                                            },
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("Fetches release notes and portable direct GitHub Release assets."),
                                                ),
                                        )
                                        .child({
                                            let v_gh = view.clone();
                                            Switch::new("pm-gh")
                                                .checked(s.enable_github_releases)
                                                .on_change(move |c, _, cx| {
                                                    let enabled = *c;
                                                    v_gh.update(cx, |app, cx| {
                                                        app.state.settings.enable_github_releases = enabled;
                                                        app.state.save_settings();
                                                        app.audit_setting_change(
                                                            "Source: GitHub Releases",
                                                            if enabled { "Enabled" } else { "Disabled" },
                                                        );
                                                        cx.notify();
                                                    });
                                                })
                                        }),
                                ),
                        )
                        .when_some(arp_entry, |this, (worst, hcolor, detail)| {
                            this.child(
                                div()
                                    .p_3()
                                    .rounded(px(8.0))
                                    .bg(cx.theme().secondary)
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap_0p5()
                                                    .child(
                                                        h_flex()
                                                            .gap_1p5()
                                                            .items_center()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_semibold()
                                                                    .text_color(cx.theme().foreground)
                                                                    .child("Windows Registry (ARP)"),
                                                            )
                                                            .child(badge_pill(
                                                                worst.label(),
                                                                hcolor,
                                                                hcolor.opacity(0.16),
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(format!(
                                                                "Built-in installed software inventory • {detail}"
                                                            )),
                                                    ),
                                            ),
                                    ),
                            )
                        })
                }),
            cx,
        ))
        .child(settings_section(
            &state.t("settings-install-defaults-section"),
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(field_label(&state.t("settings-scope-label"), cx))
                        .children(
                            [
                                (state.t("settings-scope-user"), InstallScope::User),
                                (state.t("settings-scope-machine"), InstallScope::Machine),
                            ]
                            .into_iter()
                            .map(|(lbl, sc)| {
                                let v = view.clone();
                                let audit_lbl = lbl.clone();
                                filter_chip_with_hint(
                                    &format!("scope-{sc:?}"),
                                    &lbl,
                                    s.install_scope == sc,
                                    None,
                                    Some("Default --scope passed when installing new applications"),
                                    cx,
                                    move |_, cx| {
                                        let al = audit_lbl.clone();
                                        v.update(cx, |app, cx| {
                                            app.state.settings.install_scope = sc;
                                            app.state.save_settings();
                                            app.audit_setting_change("Default Install Scope", &al);
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(field_label(&state.t("settings-arch-label"), cx))
                        .children(
                            [
                                (state.t("settings-arch-auto"), TargetArch::Auto),
                                ("x64".to_string(), TargetArch::X64),
                                ("arm64".to_string(), TargetArch::Arm64),
                            ]
                            .into_iter()
                            .map(|(lbl, arch)| {
                                let v = view.clone();
                                let audit_lbl = lbl.clone();
                                filter_chip_with_hint(
                                    &format!("arch-{arch:?}"),
                                    &lbl,
                                    s.target_arch == arch,
                                    None,
                                    Some("Preferred installer CPU architecture"),
                                    cx,
                                    move |_, cx| {
                                        let al = audit_lbl.clone();
                                        v.update(cx, |app, cx| {
                                            app.state.settings.target_arch = arch;
                                            app.state.save_settings();
                                            app.audit_setting_change("Target Architecture", &al);
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(toggle_row(
                    "inst-portable",
                    &state.t("settings-prefer-scoop"),
                    s.prefer_portable_scoop,
                    Some("Favor zero-install portable builds whenever offered"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.prefer_portable_scoop = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Prefer Portable (Scoop)",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-no-desktop",
                    &state.t("settings-no-desktop-lnk"),
                    s.no_desktop_shortcut,
                    Some("Automatically suppress newly created .lnk/.url icons added to User or Public Desktop"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.no_desktop_shortcut = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Skip Desktop Shortcuts",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-no-startmenu",
                    &state.t("settings-no-startmenu-lnk"),
                    s.no_start_menu_shortcuts,
                    Some("Suppress newly created Start Menu program shortcuts added by installers"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.no_start_menu_shortcuts = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Skip Start Menu Shortcuts",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-interactive",
                    &state.t("settings-interactive-installs"),
                    s.default_interactive_installs,
                    Some("Pass --interactive instead of --silent when installing apps (can be overridden per app)"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.default_interactive_installs = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Default Interactive Installers",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-skip-hash",
                    &state.t("settings-skip-hash"),
                    s.default_skip_hash_check,
                    Some("Not recommended — disables checksum failure blocks unless overridden per app"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.default_skip_hash_check = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Skip Installer Hash Check",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-clean",
                    &state.t("settings-clean-uninstall"),
                    s.clean_uninstall_scan,
                    Some("Scan AppData/ProgramData folders for leftovers after uninstalling an app"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.clean_uninstall_scan = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Clean Uninstall Leftover Scan",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-parallel-queue-label"), cx))
                        .children([1u8, 2, 3, 4, 5].into_iter().map(|n| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("par-{n}"),
                                &format!("{n} concurrent"),
                                s.max_parallel_downloads == n,
                                None,
                                Some("Maximum concurrent package manager operations"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.set_max_parallel_downloads(n, cx);
                                        app.audit_setting_change(
                                            "Parallel Queue Concurrency",
                                            &n.to_string(),
                                        );
                                    });
                                },
                            )
                        }))
                        .child({
                            let v_clr = view.clone();
                            Button::new("set-clear-cache")
                                .outline()
                                .xsmall()
                                .icon(IconName::Trash)
                                .label(state.t("settings-btn-clear-cache"))
                                .tooltip("Delete cached app icons, screenshots, and temp download files")
                                .on_click(move |_, window, cx| {
                                    v_clr.update(cx, |app, cx| app.clear_app_cache(window, cx));
                                })
                        }),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-cache-limit-label"), cx))
                        .children([256u32, 512, 1024, 2048].into_iter().map(|mb| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("cache-{mb}"),
                                &format!("{mb} MB"),
                                s.cache_limit_mb == mb,
                                None,
                                Some("Maximum local disk space used for cached icons and screenshots"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.set_cache_limit_mb(mb, cx);
                                        app.audit_setting_change("Cache Limit", &format!("{mb} MB"));
                                    });
                                },
                            )
                        })),
                )
                .child({
                    let v_prx = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(field_label(&state.t("settings-proxy-label"), cx))
                        .child(div().flex_1().child(Input::new(&app_root.proxy_url_input).cleanable(true)))
                        .child(
                            Button::new("set-apply-proxy")
                                .outline()
                                .xsmall()
                                .label(state.t("settings-btn-apply-proxy"))
                                .tooltip("Route Altair HTTP downloads and API checks via this proxy")
                                .on_click(move |_, window, cx| {
                                    v_prx.update(cx, |app, cx| app.apply_proxy_setting(window, cx));
                                }),
                        )
                })
                .child({
                    let v_cat = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-catalog-url-label"), cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(220.0))
                                .child(Input::new(&app_root.catalog_url_input).cleanable(true)),
                        )
                        .child(
                            Button::new("set-sync-catalog")
                                .outline()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .label(if state.syncing_remote_catalog {
                                    state.t("settings-btn-checking")
                                } else {
                                    state.t("settings-btn-check-catalog")
                                })
                                .tooltip("Check & apply remote .zst catalog updates without updating Altair")
                                .on_click(move |_, _, cx| {
                                    v_cat.update(cx, |app, cx| {
                                        app.check_remote_catalog_update(cx);
                                    });
                                }),
                        )
                })
                .child(toggle_row(
                    "inst-pwsh7",
                    &state.t("settings-prefer-pwsh7"),
                    s.prefer_pwsh7,
                    Some("Use installed PowerShell 7.x automatically for faster UAC execution and UTF-8 logging, with automatic 5.1 fallback"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.prefer_pwsh7 = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Prefer PowerShell 7",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "cat-auto-sync",
                    &state.t("settings-auto-sync-catalog"),
                    s.auto_sync_remote_catalog,
                    Some("Automatically check dcryptoniun/altair-catalog for nightly SHA-256 verified catalog updates"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.auto_sync_remote_catalog = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Auto-Sync Remote Catalog",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-hooks-enable",
                    &state.t("settings-enable-hooks"),
                    s.enable_install_hooks,
                    Some("Execute custom PowerShell commands before or after package operations"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_install_hooks = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "PowerShell Install Hooks",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .when(s.enable_install_hooks, |this| {
                    let v_hk = view.clone();
                    this.child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(2)
                                    .gap_2()
                                    .child(Input::new(&app_root.pre_hook_input).cleanable(true))
                                    .child(Input::new(&app_root.post_hook_input).cleanable(true)),
                            )
                            .child(
                                h_flex().justify_end().child(
                                    Button::new("set-save-hooks")
                                        .outline()
                                        .xsmall()
                                        .label(state.t("settings-btn-save-hooks"))
                                        .tooltip("Persist pre/post PowerShell hooks")
                                        .on_click(move |_, window, cx| {
                                            v_hk.update(cx, |app, cx| {
                                                app.save_install_hooks(window, cx);
                                            });
                                        }),
                                ),
                            ),
                    )
                }),
            cx,
        ))
}
