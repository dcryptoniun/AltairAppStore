use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::state::AltairState;
use altair_pm::ExternalReleaseSource;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

pub(super) fn render_external_releases_panel(
    app_root: &AltairApp,
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Option<AnyElement> {
    if !state.library_external_panel_open {
        return None;
    }
    let v_close = view.clone();
    let v_add = view.clone();
    let v_check_all = view.clone();
    let tracked = &state.settings.tracked_external_apps;
    let selected = state.external_source_selected;

    Some(
        div()
            .p_4()
            .rounded(px(12.0))
            .bg(cx.theme().secondary)
            .border_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .gap_2p5()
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
                                    .child(badge_pill(
                                        "GitLab • Gitea • itch.io • Dolphin",
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.14),
                                    ))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(format!(
                                                "External Release Sources ({})",
                                                tracked.len()
                                            )),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .when(!tracked.is_empty(), |row| {
                                        row.child(
                                            Button::new("ext-check-all")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::RefreshCw)
                                                .label("Check All")
                                                .on_click(move |_, _, cx| {
                                                    v_check_all.update(cx, |app, cx| {
                                                        app.check_all_external_releases(cx);
                                                    });
                                                }),
                                        )
                                    })
                                    .child(
                                        Button::new("ext-close")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .tooltip("Hide External Release Sources panel")
                                            .on_click(move |_, _, cx| {
                                                v_close.update(cx, |app, cx| {
                                                    app.state.library_external_panel_open = false;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .items_center()
                            .flex_wrap()
                            .children(
                                [
                                    (
                                        ExternalReleaseSource::GitLab,
                                        "GitLab",
                                        "Track & download releases from gitlab.com or self-hosted GitLab",
                                    ),
                                    (
                                        ExternalReleaseSource::Gitea,
                                        "Gitea / Codeberg",
                                        "Track & download releases from Codeberg, Forgejo, or Gitea",
                                    ),
                                    (
                                        ExternalReleaseSource::ItchIo,
                                        "itch.io",
                                        "Track version & upload date (opens itch.io page to download)",
                                    ),
                                    (
                                        ExternalReleaseSource::Dolphin,
                                        "Dolphin",
                                        "Track official Dolphin Emulator Windows builds ('beta' or 'release')",
                                    ),
                                ]
                                .into_iter()
                                .map(|(src, lbl, hint)| {
                                    let v = view.clone();
                                    filter_chip_with_hint(
                                        &format!("ext-src-{}", src.slug()),
                                        lbl,
                                        selected == src,
                                        None,
                                        Some(hint),
                                        cx,
                                        move |_, cx| {
                                            v.update(cx, |app, cx| {
                                                app.state.external_source_selected = src;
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
                            .flex_wrap()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(230.0))
                                    .child(Input::new(&app_root.external_target_input).small().cleanable(true)),
                            )
                            .child(
                                div()
                                    .w(px(160.0))
                                    .child(Input::new(&app_root.external_name_input).small().cleanable(true)),
                            )
                            .child(
                                div()
                                    .w(px(140.0))
                                    .child(Input::new(&app_root.external_asset_input).small().cleanable(true)),
                            )
                            .child(
                                Button::new("ext-add-btn")
                                    .primary()
                                    .small()
                                    .icon(IconName::Plus)
                                    .disabled(state.external_adding)
                                    .label(if state.external_adding {
                                        "Checking…"
                                    } else {
                                        "Add & Check"
                                    })
                                    .on_click(move |_, window, cx| {
                                        v_add.update(cx, |app, cx| {
                                            app.add_and_check_external_release(window, cx);
                                        });
                                    }),
                            ),
                    )
                    .when(selected == ExternalReleaseSource::ItchIo, |box_el| {
                        box_el.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("itch.io tracks latest version & upload date only — downloads open the verified itch.io page in your browser."),
                        )
                    })
                    .when(tracked.is_empty(), |box_el| {
                        box_el.child(
                            div()
                                .py_2()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("No external release entries yet. Pick a host above (e.g. group/project, codeberg.org/owner/repo, creator.itch.io/game, or Dolphin 'beta') and click Add & Check."),
                        )
                    })
                    .children(tracked.iter().enumerate().map(|(idx, entry)| {
                        let id_chk = entry.id.clone();
                        let id_dl = entry.id.clone();
                        let id_mark = entry.id.clone();
                        let id_rm = entry.id.clone();
                        let page_open = entry.latest_page_url.clone();
                        let loc_open = entry.install_location.clone();
                        let busy = state.external_busy_ids.contains(&entry.id);
                        let has_update = entry.has_update();
                        let v_chk = view.clone();
                        let v_dl = view.clone();
                        let v_mark = view.clone();
                        let v_rm = view.clone();

                        let src_label = ExternalReleaseSource::parse_cli(&entry.source)
                            .map(|s| s.display_name())
                            .unwrap_or("External");
                        let ver_text = match (&entry.installed_version, &entry.latest_version) {
                            (Some(inst), Some(lat)) if has_update => {
                                format!("{inst} → {lat} • Update")
                            }
                            (Some(inst), Some(_)) => format!("{inst} • Up to date"),
                            (None, Some(lat)) => format!("Latest: {lat}"),
                            (Some(inst), None) => format!("Installed: {inst}"),
                            (None, None) => "Not checked yet".to_string(),
                        };
                        let ver_fg = if has_update {
                            cx.theme().warning
                        } else if entry.installed_version.is_some() && entry.latest_version.is_some() {
                            cx.theme().success
                        } else {
                            cx.theme().muted_foreground
                        };
                        let has_direct = !entry.browser_only && entry.latest_asset_url.is_some();

                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .p_2p5()
                            .rounded(px(8.0))
                            .bg(cx.theme().popover)
                            .border_1()
                            .border_color(if entry.last_error.is_some() {
                                cx.theme().warning.opacity(0.6)
                            } else if has_update {
                                cx.theme().accent.opacity(0.55)
                            } else {
                                cx.theme().border
                            })
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(220.0))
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
                                                    .child(entry.name.clone()),
                                            )
                                            .child(badge_pill(
                                                src_label,
                                                cx.theme().primary,
                                                cx.theme().primary.opacity(0.14),
                                            ))
                                            .child(badge_pill(&ver_text, ver_fg, ver_fg.opacity(0.14)))
                                            .child(badge_pill(
                                                if entry.browser_only {
                                                    "Browser Only"
                                                } else if has_direct {
                                                    "Direct Download"
                                                } else {
                                                    "No Win Asset"
                                                },
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(match (&entry.latest_asset_name, &entry.last_checked_at) {
                                                (Some(asset), Some(ts)) => {
                                                    format!("{} • {} • Checked {ts}", entry.target, asset)
                                                }
                                                (None, Some(ts)) => {
                                                    format!("{} • Checked {ts}", entry.target)
                                                }
                                                _ => entry.target.clone(),
                                            }),
                                    )
                                    .when_some(entry.last_error.as_deref(), |col, err| {
                                        col.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().warning)
                                                .truncate()
                                                .child(format!("Last check error: {err}")),
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .flex_wrap()
                                    .child(
                                        Button::new(SharedString::from(format!("ext-chk-{idx}")))
                                            .outline()
                                            .xsmall()
                                            .disabled(busy)
                                            .icon(IconName::RefreshCw)
                                            .label(if busy { "…" } else { "Check" })
                                            .on_click(move |_, _, cx| {
                                                let id = id_chk.clone();
                                                v_chk.update(cx, |app, cx| {
                                                    app.check_external_release(id, cx);
                                                });
                                            }),
                                    )
                                    .when(has_direct, |row| {
                                        let lbl = if has_update {
                                            "Update"
                                        } else {
                                            "Download"
                                        };
                                        row.child(
                                            Button::new(SharedString::from(format!("ext-dl-{idx}")))
                                                .primary()
                                                .xsmall()
                                                .disabled(busy)
                                                .icon(IconName::Download)
                                                .label(lbl)
                                                .tooltip("Download latest Windows asset (.zip updates in-place preserving user data)")
                                                .on_click(move |_, _, cx| {
                                                    let id = id_dl.clone();
                                                    v_dl.update(cx, |app, cx| {
                                                        app.download_or_open_external_release(id, cx);
                                                    });
                                                }),
                                        )
                                    })
                                    .when_some(page_open, |row, page| {
                                        row.child(
                                            Button::new(SharedString::from(format!("ext-open-{idx}")))
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::ExternalLink)
                                                .label("Open Page")
                                                .tooltip("Open the release page in your browser")
                                                .on_click(move |_, _, cx| {
                                                    if altair_pm::validate_external_https_url(&page).is_ok() {
                                                        cx.open_url(&page);
                                                    }
                                                }),
                                        )
                                    })
                                    .when(entry.latest_version.is_some() && (has_update || entry.installed_version.is_none()), |row| {
                                        row.child(
                                            Button::new(SharedString::from(format!("ext-mark-{idx}")))
                                                .ghost()
                                                .xsmall()
                                                .icon(IconName::Check)
                                                .label("Mark Installed")
                                                .tooltip("Record the latest version as installed locally")
                                                .on_click(move |_, _, cx| {
                                                    let id = id_mark.clone();
                                                    v_mark.update(cx, |app, cx| {
                                                        app.mark_external_release_installed(&id, cx);
                                                    });
                                                }),
                                        )
                                    })
                                    .when_some(loc_open, |row, loc| {
                                        row.child(
                                            Button::new(SharedString::from(format!("ext-dir-{idx}")))
                                                .ghost()
                                                .xsmall()
                                                .icon(IconName::FolderOpen)
                                                .tooltip("Open portable install folder in Explorer")
                                                .on_click(move |_, _, cx| {
                                                    cx.open_with_system(Path::new(&loc));
                                                }),
                                        )
                                    })
                                    .child(
                                        Button::new(SharedString::from(format!("ext-rm-{idx}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Trash)
                                            .tooltip("Stop tracking (local files remain untouched)")
                                            .on_click(move |_, _, cx| {
                                                let id = id_rm.clone();
                                                v_rm.update(cx, |app, cx| {
                                                    app.remove_external_release(&id, cx);
                                                });
                                            }),
                                    ),
                            )
                    })),
            )
            .into_any_element(),
    )
}
