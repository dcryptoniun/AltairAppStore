use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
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

pub(super) fn render_contributors_section(
    state: &AltairState,
    view: Entity<AltairApp>,
    border: Hsla,
    cx: &App,
) -> Div {
    let primary = cx.theme().primary;
    let contributors = &state.github_contributors;
    let count = contributors.len();
    let v_refresh = view;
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
                            v_flex()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            Icon::new(IconName::Heart)
                                                .small()
                                                .text_color(cx.theme().accent),
                                        )
                                        .child(
                                            div()
                                                .text_base()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("about-contributors-heading")),
                                        )
                                        .when(count > 0, |row| {
                                            row.child(badge_pill(
                                                &count.to_string(),
                                                primary,
                                                primary.opacity(0.14),
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("about-contributors-subtitle")),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    Button::new("about-contributors-refresh")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::RefreshCw)
                                        .loading(state.loading_contributors)
                                        .label(state.t("action-refresh"))
                                        .on_click(move |_, _, cx| {
                                            v_refresh.update(cx, |app, cx| {
                                                app.refresh_github_contributors(true, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("about-contributors-cta")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::Github)
                                        .label(state.t("about-contributors-cta"))
                                        .tooltip("https://github.com/dcryptoniun/AltairAppStore/blob/main/CONTRIBUTING.md#contributor-ranks--stamps")
                                        .on_click(|_, _, cx| {
                                            cx.open_url(
                                                "https://github.com/dcryptoniun/AltairAppStore/blob/main/CONTRIBUTING.md#contributor-ranks--stamps",
                                            );
                                        }),
                                ),
                        ),
                )
                .child(if contributors.is_empty() && state.loading_contributors {
                    div()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(cx.theme().secondary)
                        .border_1()
                        .border_color(border.opacity(0.6))
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("about-contributors-loading"))
                } else if contributors.is_empty() {
                    let msg = if state.contributors_error.is_some() {
                        state.t("about-contributors-offline")
                    } else {
                        state.t("about-contributors-empty")
                    };
                    div()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(cx.theme().secondary)
                        .border_1()
                        .border_color(border.opacity(0.6))
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(msg)
                } else {
                    div().grid().grid_cols(2).gap_2().children(
                        contributors.iter().enumerate().map(|(idx, person)| {
                            let url = person.html_url.clone();
                            let commits_lbl = state.tf(
                                "about-contributors-commits",
                                &[("count", altair_core::FluentValue::from(person.contributions as i64))],
                            );
                            let prs_lbl = if person.merged_prs > 0 {
                                Some(state.tf(
                                    "about-contributors-prs",
                                    &[("count", altair_core::FluentValue::from(person.merged_prs as i64))],
                                ))
                            } else {
                                None
                            };
                            let count_badge = prs_lbl.unwrap_or(commits_lbl);
                            let maintainer_lbl = state.t("about-contributors-maintainer");
                            let rank_lbl = person
                                .rank
                                .as_deref()
                                .and_then(altair_core::rank_display_label);
                            let accent = cx.theme().accent;
                            let success = cx.theme().success;
                            let mut stamps_tip = String::new();
                            for sid in &person.stamps {
                                if let Some(meta) = altair_core::stamp_meta(sid) {
                                    if !stamps_tip.is_empty() {
                                        stamps_tip.push_str(" • ");
                                    }
                                    stamps_tip.push_str(meta.label);
                                    stamps_tip.push_str(": ");
                                    stamps_tip.push_str(meta.tooltip);
                                }
                            }
                            let card = div()
                                .id(SharedString::from(format!("about-contrib-{idx}")))
                                .p_2p5()
                                .rounded(px(8.0))
                                .bg(cx.theme().secondary)
                                .border_1()
                                .border_color(if person.is_maintainer {
                                    primary.opacity(0.45)
                                } else {
                                    border.opacity(0.6)
                                })
                                .cursor_pointer()
                                .hover(move |s| s.border_color(primary.opacity(0.65)))
                                .on_click(move |_, _, cx| cx.open_url(&url));
                            let card = if !stamps_tip.is_empty() {
                                card.tooltip(move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(stamps_tip.clone())
                                        .build(window, cx)
                                })
                            } else {
                                card
                            };
                            card.child(
                                v_flex()
                                    .gap_1p5()
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .flex_wrap()
                                            .gap_1p5()
                                            .child(
                                                h_flex()
                                                    .gap_1p5()
                                                    .items_center()
                                                    .flex_wrap()
                                                    .child(
                                                        Icon::new(IconName::Github)
                                                            .xsmall()
                                                            .text_color(primary),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_semibold()
                                                            .text_color(cx.theme().foreground)
                                                            .child(format!("@{}", person.login)),
                                                    )
                                                    .when(person.is_maintainer, |r| {
                                                        r.child(badge_pill(
                                                            &maintainer_lbl,
                                                            primary,
                                                            primary.opacity(0.16),
                                                        ))
                                                    })
                                                    .when_some(rank_lbl, |r, title| {
                                                        r.child(badge_pill(
                                                            title,
                                                            accent,
                                                            accent.opacity(0.14),
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                h_flex()
                                                    .gap_1p5()
                                                    .items_center()
                                                    .child(badge_pill(
                                                        &count_badge,
                                                        cx.theme().muted_foreground,
                                                        cx.theme().popover,
                                                    ))
                                                    .child(
                                                        Icon::new(IconName::ExternalLink)
                                                            .xsmall()
                                                            .text_color(cx.theme().muted_foreground),
                                                    ),
                                            ),
                                    )
                                    .when(!person.repos.is_empty() || !person.stamps.is_empty(), |col| {
                                        col.child(
                                            h_flex()
                                                .flex_wrap()
                                                .gap_1()
                                                .items_center()
                                                .children(person.repos.iter().filter_map(|r| {
                                                    altair_core::repo_badge_label(r).map(|lbl| {
                                                        badge_pill(lbl, success, success.opacity(0.12))
                                                    })
                                                }))
                                                .children(person.stamps.iter().filter_map(|sid| {
                                                    altair_core::stamp_meta(sid).map(|meta| {
                                                        badge_pill(
                                                            &format!("{} {}", meta.emoji, meta.label),
                                                            cx.theme().foreground,
                                                            cx.theme().popover,
                                                        )
                                                    })
                                                })),
                                        )
                                    }),
                            )
                        }),
                    )
                }),
        )
}

pub(super) fn render_third_party_libraries_section(
    state: &AltairState,
    view: Entity<AltairApp>,
    border: Hsla,
    cx: &App,
) -> Div {
    let total_libs: usize = THIRD_PARTY_LIBRARIES.iter().map(|c| c.items.len()).sum();
    let v_toggle_libs = view.clone();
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
                                                    Icon::new(if state.about_libraries_expanded {
                                                        IconName::ChevronUp
                                                    } else {
                                                        IconName::ChevronDown
                                                    })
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
                    let libs_list =
                        v_flex()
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
                                    .child(div().grid().grid_cols(2).gap_2().children(
                                        cat.items.iter().map(|lib| {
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
                                                                            cx.theme().foreground,
                                                                        )
                                                                        .child(lib.name),
                                                                )
                                                                .child(badge_pill(
                                                                    lib.license,
                                                                    cx.theme().muted_foreground,
                                                                    cx.theme().popover,
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(lib.purpose),
                                                        ),
                                                )
                                        }),
                                    ))
                            }));

                    this.child(libs_list)
                }),
        )
}

pub(super) fn info_tile(label: &str, value: &str, sub: &str, cx: &App) -> Div {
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
pub(super) fn related_repo_card(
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
