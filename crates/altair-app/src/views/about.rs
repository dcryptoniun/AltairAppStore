use crate::app::AltairApp;
use crate::components::{altair_logo, badge_pill, dev_build_badge, hover_card_div, sticky_page};
use crate::state::{AltairState, Screen, SelfUpdateStatus};
use crate::views::changelog::{
    BUNDLED_CHANGELOG, parse_changelog_sections, render_self_update_actions,
};
use altair_core::is_debug_build;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

struct LibraryCredit {
    name: &'static str,
    license: &'static str,
    purpose: &'static str,
}

struct LibraryCategory {
    key: &'static str,
    title: &'static str,
    items: &'static [LibraryCredit],
}

const THIRD_PARTY_LIBRARIES: &[LibraryCategory] = &[
    LibraryCategory {
        key: "ui",
        title: "UI, Graphics & Assets",
        items: &[
            LibraryCredit {
                name: "gpui-kit",
                license: "Apache-2.0",
                purpose: "GPU-accelerated desktop UI framework and theme facade",
            },
            LibraryCredit {
                name: "gpui-component / gpui-base",
                license: "Apache-2.0",
                purpose: "Buttons, switches, tabs, dropdowns, virtual lists, and scrollbars",
            },
            LibraryCredit {
                name: "gpui-kit-assets",
                license: "Apache-2.0",
                purpose: "Embedded Lucide vector UI icons",
            },
            LibraryCredit {
                name: "image",
                license: "MIT / Apache-2.0",
                purpose: "PNG icon & tray badge decoding and compositing",
            },
            LibraryCredit {
                name: "raw-window-handle",
                license: "MIT / Apache-2.0 / Zlib",
                purpose: "Native Win32 HWND window handle interoperability",
            },
        ],
    },
    LibraryCategory {
        key: "async-net",
        title: "Async Runtime & Networking",
        items: &[
            LibraryCredit {
                name: "tokio",
                license: "MIT",
                purpose: "Multi-threaded async runtime, process streaming, and timers",
            },
            LibraryCredit {
                name: "reqwest (rustls)",
                license: "MIT / Apache-2.0",
                purpose: "HTTPS client for catalog sync, icons, and GitHub Releases",
            },
        ],
    },
    LibraryCategory {
        key: "storage-crypto",
        title: "Catalog Storage, Compression & Verification",
        items: &[
            LibraryCredit {
                name: "rusqlite (SQLite + FTS5)",
                license: "MIT",
                purpose: "Embedded local catalog database and full-text search index",
            },
            LibraryCredit {
                name: "zstd",
                license: "BSD-3-Clause",
                purpose: "High-ratio streaming decompression for catalog.sqlite.zst",
            },
            LibraryCredit {
                name: "zip",
                license: "MIT",
                purpose: "source2.msix & portable self-update ZIP extraction",
            },
            LibraryCredit {
                name: "sha2 & hex",
                license: "MIT / Apache-2.0",
                purpose: "Fail-closed SHA-256 checksum verification",
            },
        ],
    },
    LibraryCategory {
        key: "windows-tools",
        title: "Windows API & Packaging Ecosystem",
        items: &[
            LibraryCredit {
                name: "windows",
                license: "MIT / Apache-2.0",
                purpose: "Win32 ShellExecute UAC, NLA connectivity, power, and Toast notifications",
            },
            LibraryCredit {
                name: "winreg & winresource",
                license: "MIT",
                purpose: "Windows ARP Registry scanner, PATH registration, and EXE manifests",
            },
            LibraryCredit {
                name: "Inno Setup",
                license: "Inno Setup License",
                purpose: "64-bit native Windows installer compiler",
            },
            LibraryCredit {
                name: "WinGet / Scoop / Chocolatey",
                license: "MIT / Apache-2.0",
                purpose: "Package installation, upgrades, pins, and repository sources",
            },
        ],
    },
    LibraryCategory {
        key: "core-i18n",
        title: "Localization, Config & Diagnostics",
        items: &[
            LibraryCredit {
                name: "fluent-bundle & unic-langid",
                license: "MIT / Apache-2.0",
                purpose: "Project Fluent (.ftl) multi-language localization engine",
            },
            LibraryCredit {
                name: "serde / serde_json / toml",
                license: "MIT / Apache-2.0",
                purpose: "Settings, themes, Starter Pack bundles, and manifest parsing",
            },
            LibraryCredit {
                name: "chrono & semver",
                license: "MIT / Apache-2.0",
                purpose: "Timestamps, elapsed timers, and semantic version comparisons",
            },
            LibraryCredit {
                name: "anyhow & thiserror",
                license: "MIT / Apache-2.0",
                purpose: "Structured domain and provider error handling",
            },
            LibraryCredit {
                name: "tracing & tracing-subscriber",
                license: "MIT",
                purpose: "Diagnostic logging and telemetry-free troubleshooting traces",
            },
            LibraryCredit {
                name: "directories",
                license: "MIT / Apache-2.0",
                purpose: "Windows KnownFolders & portable data directory resolution",
            },
            LibraryCredit {
                name: "rust-embed",
                license: "MIT",
                purpose: "Compile-time embedded icons, themes, and localization bundles",
            },
        ],
    },
];

/// Unified About Screen: App Version & Updater, Sponsor Links, Expandable Changelog, and Libraries.
pub fn render_about(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let primary = cx.theme().primary;
    let border = cx.theme().border;
    let channel = altair_pm::current_altair_install_channel(state.paths.is_portable);

    let v_check = view.clone();
    let v_dl = view.clone();
    let v_inst = view.clone();
    let v_sup = view.clone();
    let v_toggle_chg = view.clone();
    let v_toggle_libs = view.clone();

    let source_md = state
        .remote_changelog
        .as_deref()
        .unwrap_or(BUNDLED_CHANGELOG);
    let sections = parse_changelog_sections(source_md);

    let header = div()
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(primary.opacity(0.35))
        .child(
            v_flex()
                .gap_4()
                .w_full()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_4()
                        .child(
                            h_flex()
                                .gap_4()
                                .items_center()
                                .child(altair_logo(58.0))
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .flex_wrap()
                                                .child(
                                                    div()
                                                        .text_2xl()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Altair App Store"),
                                                )
                                                .child(badge_pill(
                                                    concat!("v", env!("CARGO_PKG_VERSION")),
                                                    primary,
                                                    primary.opacity(0.16),
                                                ))
                                                .child(badge_pill(
                                                    channel.display_label(),
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.14),
                                                ))
                                                .when(is_debug_build(), |b| {
                                                    b.child(dev_build_badge("about-dev-badge", cx))
                                                }),
                                        )
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(state.t("about-subtitle")),
                                                )
                                                .child(
                                                    Button::new("about-author-github")
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::Github)
                                                        .label("Mayank Meena (@dcryptoniun)")
                                                        .tooltip(
                                                            "Open Mayank Meena (@dcryptoniun) on GitHub",
                                                        )
                                                        .on_click(|_, _, cx| {
                                                            cx.open_url(
                                                                "https://github.com/dcryptoniun",
                                                            )
                                                        }),
                                                ),
                                        ),
                                ),
                        )
                        .child(render_self_update_actions(
                            &state.self_update,
                            channel,
                            v_check,
                            v_dl,
                            v_inst,
                            cx,
                        )),
                )
                .when_some(
                    match &state.self_update {
                        SelfUpdateStatus::Downloading { percent, .. } => Some(*percent),
                        _ => None,
                    },
                    |this, pct| {
                        this.child(
                            Progress::new("about-self-update-prog")
                                .loading(pct <= 0.5)
                                .value(pct),
                        )
                    },
                )
                .when_some(
                    match &state.self_update {
                        SelfUpdateStatus::Available(rel)
                        | SelfUpdateStatus::ReadyToInstall { release: rel, .. }
                            if !rel.notes.trim().is_empty() =>
                        {
                            Some((rel.tag_name.clone(), rel.notes.clone()))
                        }
                        _ => None,
                    },
                    |this, (tag, notes)| {
                        this.child(
                            div()
                                .p_3()
                                .rounded(px(10.0))
                                .bg(cx.theme().secondary)
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().accent)
                                                .child(format!("Release Notes for {tag}")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .child(notes),
                                        ),
                                ),
                        )
                    },
                )
                .when_some(
                    match &state.self_update {
                        SelfUpdateStatus::Failed(err) => Some(err.clone()),
                        _ => None,
                    },
                    |this, err| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(format!("Self-update error: {err}")),
                        )
                    },
                ),
        );

    let bmc_bg = rgb(0xFFDD00);
    let bmc_hover = rgb(0xFFE84D);
    let bmc_border = rgb(0xEAB308);
    let bmc_ink = rgb(0x111827);

    let total_libs: usize = THIRD_PARTY_LIBRARIES.iter().map(|c| c.items.len()).sum();

    let body = v_flex()
        .gap_4()
        .w_full()
        // Sponsor & Community Support Strip
        .child(
            div()
                .p_5()
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(border)
                .child(
                    v_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .justify_center()
                                .child(badge_pill(
                                    "MIT / APACHE-2.0 • ZERO TELEMETRY",
                                    cx.theme().success,
                                    cx.theme().success.opacity(0.16),
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("about-free-forever")),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .justify_center()
                                .items_center()
                                .flex_wrap()
                                .gap_3()
                                .child(
                                    Button::new("about-spon-gh")
                                        .primary()
                                        .icon(IconName::Heart)
                                        .label("Sponsor on GitHub (@dcryptoniun)")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://github.com/sponsors/dcryptoniun")
                                        }),
                                )
                                .child(
                                    Button::new("about-star-gh")
                                        .outline()
                                        .icon(IconName::Star)
                                        .label(state.t("tb-star-github"))
                                        .tooltip(
                                            "Open dcryptoniun/AltairAppStore on GitHub to star the repo",
                                        )
                                        .on_click(|_, _, cx| {
                                            cx.open_url(
                                                "https://github.com/dcryptoniun/AltairAppStore",
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .id("about-spon-bmc")
                                        .h(px(34.0))
                                        .px_4()
                                        .rounded(px(8.0))
                                        .bg(bmc_bg)
                                        .border_1()
                                        .border_color(bmc_border)
                                        .text_color(bmc_ink)
                                        .shadow_sm()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .hover(move |s| s.bg(bmc_hover).shadow_md())
                                        .tooltip(|window, cx| {
                                            Tooltip::new("Buy Mayank Meena a Coffee")
                                                .build(window, cx)
                                        })
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://buymeacoffee.com/mayankmeena")
                                        })
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(
                                                    Icon::new(IconName::Coffee)
                                                        .small()
                                                        .text_color(bmc_ink),
                                                )
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(bmc_ink)
                                                        .child("Buy Me a Coffee"),
                                                ),
                                        ),
                                )
                                .child(
                                    Button::new("about-spon-ger")
                                        .ghost()
                                        .icon(IconName::Globe)
                                        .label("gerstudio.com")
                                        .tooltip("Visit gerstudio.com")
                                        .on_click(|_, _, cx| cx.open_url("https://gerstudio.com")),
                                ),
                        ),
                ),
        )
        // Quick Info Cards Grid
        .child(
            div()
                .grid()
                .grid_cols(4)
                .gap_3()
                .child(info_tile(
                    &state.t("about-tile-build"),
                    concat!("Rust Edition 2024 • v", env!("CARGO_PKG_VERSION")),
                    channel.display_label(),
                    cx,
                ))
                .child(info_tile(
                    &state.t("about-tile-license"),
                    "MIT OR Apache-2.0",
                    "Zero Telemetry • Open Source",
                    cx,
                ))
                .child(
                    hover_card_div("about-open-website", cx)
                        .p_3()
                        .rounded(px(12.0))
                        .cursor_pointer()
                        .tooltip(|window, cx| {
                            Tooltip::new("Open https://altair.gerstudio.com in your browser")
                                .build(window, cx)
                        })
                        .on_click(|_, _, cx| cx.open_url("https://altair.gerstudio.com"))
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.t("about-tile-catalog")),
                                        )
                                        .child(
                                            Icon::new(IconName::ExternalLink)
                                                .xsmall()
                                                .text_color(cx.theme().muted_foreground),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(primary)
                                        .child("altair.gerstudio.com"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("SHA-256 Verified Releases"),
                                ),
                        ),
                )
                .child(
                    hover_card_div("about-open-support", cx)
                        .p_3()
                        .rounded(px(12.0))
                        .cursor_pointer()
                        .tooltip(|window, cx| {
                            Tooltip::new(
                                "Open Support, GitHub Issues, Activity Logs & Local Diagnostics",
                            )
                            .build(window, cx)
                        })
                        .on_click(move |_, _, cx| {
                            v_sup.update(cx, |app, cx| {
                                app.navigate(Screen::Support, cx);
                            });
                        })
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.t("about-tile-help")),
                                        )
                                        .child(
                                            Icon::new(IconName::ChevronRight)
                                                .xsmall()
                                                .text_color(cx.theme().muted_foreground),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("nav-support")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(primary)
                                        .child(state.t("about-tile-help-sub")),
                                ),
                        ),
                ),
        )
        // Related Repositories Section (above collapsible panels)
        .child(
            div()
                .p_4()
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(border)
                .child(
                    v_flex()
                        .gap_3()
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
                                        .child(
                                            Icon::new(IconName::Github)
                                                .small()
                                                .text_color(primary),
                                        )
                                        .child(
                                            div()
                                                .text_base()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("about-repos-heading")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("about-repos-subtitle")),
                                ),
                        )
                        .child(
                            div()
                                .grid()
                                .grid_cols(2)
                                .gap_3()
                                .child(related_repo_card(
                                    "about-repo-website",
                                    IconName::Globe,
                                    &state.t("about-repo-website-title"),
                                    "dcryptoniun/altair-website",
                                    &state.t("about-repo-website-desc"),
                                    &state.t("about-repo-open-btn"),
                                    "https://github.com/dcryptoniun/altair-website",
                                    cx,
                                ))
                                .child(related_repo_card(
                                    "about-repo-catalog",
                                    IconName::Package,
                                    &state.t("about-repo-catalog-title"),
                                    "dcryptoniun/altair-catalog",
                                    &state.t("about-repo-catalog-desc"),
                                    &state.t("about-repo-open-btn"),
                                    "https://github.com/dcryptoniun/altair-catalog",
                                    cx,
                                )),
                        ),
                ),
        )
        // Expandable Release Changelog Section
        .child(
            div()
                .p_4()
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(border)
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .id("about-changelog-trigger")
                                .w_full()
                                .p_1p5()
                                .rounded(px(10.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(cx.theme().secondary.opacity(0.65)))
                                .on_click(move |_, _, cx| {
                                    v_toggle_chg.update(cx, |app, cx| {
                                        app.state.about_changelog_expanded =
                                            !app.state.about_changelog_expanded;
                                        if app.state.about_changelog_expanded
                                            && app.state.remote_changelog.is_none()
                                        {
                                            app.refresh_remote_changelog(cx);
                                        }
                                        cx.notify();
                                    });
                                })
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(
                                                    Icon::new(IconName::Sparkles)
                                                        .small()
                                                        .text_color(primary),
                                                )
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(state.t("about-changelog-heading")),
                                                )
                                                .child(badge_pill(
                                                    &format!("{} releases", sections.len()),
                                                    primary,
                                                    primary.opacity(0.14),
                                                )),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1()
                                                .items_center()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(if state.about_changelog_expanded {
                                                    state.t("about-collapse")
                                                } else {
                                                    state.t("about-expand")
                                                })
                                                .child(
                                                    Icon::new(if state.about_changelog_expanded {
                                                        IconName::ChevronUp
                                                    } else {
                                                        IconName::ChevronDown
                                                    })
                                                    .xsmall(),
                                                ),
                                        ),
                                ),
                        )
                        .when(state.about_changelog_expanded, |this| {
                            let release_list = v_flex()
                                .gap_3()
                                .children(sections.into_iter().map(|sec| {
                                    let badge_text = sec
                                        .date
                                        .as_deref()
                                        .map(|d| format!("v{} • {d}", sec.version))
                                        .unwrap_or_else(|| format!("v{}", sec.version));
                                    let is_current = sec.version == env!("CARGO_PKG_VERSION");

                                    let card = if is_current {
                                        div()
                                            .id(SharedString::from(format!(
                                                "chg-sec-{}",
                                                sec.version
                                            )))
                                            .bg(cx.theme().secondary)
                                            .border_1()
                                            .border_color(primary.opacity(0.45))
                                            .hover(move |s| {
                                                s.border_color(primary.opacity(0.75)).shadow_sm()
                                            })
                                    } else {
                                        hover_card_div(
                                            SharedString::from(format!(
                                                "chg-sec-{}",
                                                sec.version
                                            )),
                                            cx,
                                        )
                                    };
                                    card.p_4().rounded(px(12.0)).child(
                                        v_flex()
                                            .gap_2p5()
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .child(
                                                        h_flex()
                                                            .gap_2()
                                                            .items_center()
                                                            .child(badge_pill(
                                                                &badge_text,
                                                                primary,
                                                                primary.opacity(0.16),
                                                            ))
                                                            .when(is_current, |b| {
                                                                b.child(badge_pill(
                                                                    "Installed",
                                                                    cx.theme().success,
                                                                    cx.theme()
                                                                        .success
                                                                        .opacity(0.16),
                                                                ))
                                                            }),
                                                    )
                                                    .child(
                                                        Button::new(SharedString::from(format!(
                                                            "chg-gh-{}",
                                                            sec.version
                                                        )))
                                                        .ghost()
                                                        .xsmall()
                                                        .icon(IconName::ExternalLink)
                                                        .label("GitHub Release")
                                                        .on_click({
                                                            let ver = sec.version.clone();
                                                            move |_, _, cx| {
                                                                cx.open_url(&format!(
                                                                    "https://github.com/dcryptoniun/AltairAppStore/releases/tag/v{ver}"
                                                                ));
                                                            }
                                                        }),
                                                    ),
                                            )
                                            .children(sec.groups.into_iter().map(|grp| {
                                                let grp_color = match grp.title.as_str() {
                                                    "Added" => cx.theme().success,
                                                    "Fixed" => cx.theme().accent,
                                                    "Removed" => cx.theme().warning,
                                                    _ => primary,
                                                };
                                                v_flex()
                                                    .gap_1()
                                                    .child(badge_pill(
                                                        &grp.title,
                                                        grp_color,
                                                        grp_color.opacity(0.14),
                                                    ))
                                                    .children(grp.items.into_iter().map(|item| {
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .pl_2()
                                                            .child(format!("• {item}"))
                                                    }))
                                            })),
                                    )
                                }));

                            this.child(release_list)
                        }),
                ),
        )
        // Expandable Third-Party Libraries & SDKs Panel
        .child(
            div()
                .p_4()
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(border)
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .id("about-libs-trigger")
                                .w_full()
                                .p_1p5()
                                .rounded(px(10.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(cx.theme().secondary.opacity(0.65)))
                                .on_click(move |_, _, cx| {
                                    v_toggle_libs.update(cx, |app, cx| {
                                        app.state.about_libraries_expanded =
                                            !app.state.about_libraries_expanded;
                                        cx.notify();
                                    });
                                })
                                .child(
                                    v_flex()
                                        .gap_1p5()
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    h_flex()
                                                        .gap_2()
                                                        .items_center()
                                                        .child(
                                                            Icon::new(IconName::Package)
                                                                .small()
                                                                .text_color(cx.theme().accent),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_base()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .child(state.t("about-libs-heading")),
                                                        )
                                                        .child(badge_pill(
                                                            &format!("{total_libs} Crates & SDKs"),
                                                            cx.theme().accent,
                                                            cx.theme().accent.opacity(0.14),
                                                        )),
                                                )
                                                .child(
                                                    h_flex()
                                                        .gap_1()
                                                        .items_center()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(if state.about_libraries_expanded {
                                                            state.t("about-collapse")
                                                        } else {
                                                            state.t("about-expand")
                                                        })
                                                        .child(
                                                            Icon::new(
                                                                if state.about_libraries_expanded {
                                                                    IconName::ChevronUp
                                                                } else {
                                                                    IconName::ChevronDown
                                                                },
                                                            )
                                                            .xsmall(),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.t("about-libs-subtitle")),
                                        ),
                                ),
                        )
                        .when(state.about_libraries_expanded, |this| {
                            let libs_list = v_flex()
                                .gap_3()
                                .children(THIRD_PARTY_LIBRARIES.iter().map(|cat| {
                                    v_flex()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(cat.title),
                                        )
                                        .child(
                                            div()
                                                .grid()
                                                .grid_cols(2)
                                                .gap_2()
                                                .children(cat.items.iter().map(|lib| {
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "lib-{}-{}",
                                                            cat.key, lib.name
                                                        )))
                                                        .p_2p5()
                                                        .rounded(px(8.0))
                                                        .bg(cx.theme().secondary)
                                                        .border_1()
                                                        .border_color(border.opacity(0.6))
                                                        .child(
                                                            v_flex()
                                                                .gap_0p5()
                                                                .child(
                                                                    h_flex()
                                                                        .justify_between()
                                                                        .items_center()
                                                                        .gap_2()
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .font_semibold()
                                                                                .text_color(
                                                                                    cx.theme()
                                                                                        .foreground,
                                                                                )
                                                                                .child(lib.name),
                                                                        )
                                                                        .child(badge_pill(
                                                                            lib.license,
                                                                            cx.theme()
                                                                                .muted_foreground,
                                                                            cx.theme().popover,
                                                                        )),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(
                                                                            cx.theme()
                                                                                .muted_foreground,
                                                                        )
                                                                        .child(lib.purpose),
                                                                ),
                                                        )
                                                })),
                                        )
                                }));

                            this.child(libs_list)
                        }),
                ),
        );

    sticky_page(
        "scroll-about",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
    .into_any_element()
}

fn info_tile(label: &str, value: &str, sub: &str, cx: &App) -> Div {
    div()
        .p_3()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(value.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(sub.to_string()),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn related_repo_card(
    id: &'static str,
    icon: IconName,
    title: &str,
    slug: &'static str,
    description: &str,
    open_label: &str,
    url: &'static str,
    cx: &App,
) -> Div {
    let primary = cx.theme().primary;
    div()
        .p_3p5()
        .rounded(px(12.0))
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().border.opacity(0.75))
        .child(
            v_flex()
                .gap_2()
                .justify_between()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .child(Icon::new(icon).xsmall().text_color(primary))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(title.to_string()),
                                        ),
                                )
                                .child(badge_pill(
                                    slug,
                                    cx.theme().muted_foreground,
                                    cx.theme().popover,
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(description.to_string()),
                        ),
                )
                .child(
                    h_flex().justify_end().child(
                        Button::new(SharedString::from(format!("{id}-btn")))
                            .outline()
                            .xsmall()
                            .icon(IconName::Github)
                            .label(open_label.to_string())
                            .tooltip(url)
                            .on_click(move |_, _, cx| cx.open_url(url)),
                    ),
                ),
        )
}
