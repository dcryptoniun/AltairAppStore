use crate::app::AltairApp;
use crate::components::{altair_logo, badge_pill, hover_card_div, sticky_page};
use crate::state::{AltairState, SelfUpdateStatus};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const BUNDLED_CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangelogGroup {
    pub title: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangelogReleaseSection {
    pub version: String,
    pub date: Option<String>,
    pub groups: Vec<ChangelogGroup>,
}

/// Parses Keep-a-Changelog Markdown into structured release cards (skipping empty `[Unreleased]`).
pub fn parse_changelog_sections(raw: &str) -> Vec<ChangelogReleaseSection> {
    let mut sections: Vec<ChangelogReleaseSection> = Vec::new();
    let mut current: Option<ChangelogReleaseSection> = None;
    let mut current_group: Option<ChangelogGroup> = None;

    let flush_group = |sec: &mut Option<ChangelogReleaseSection>,
                       grp: &mut Option<ChangelogGroup>| {
        if let Some(g) = grp.take()
            && !g.items.is_empty()
            && let Some(s) = sec.as_mut()
        {
            s.groups.push(g);
        }
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("## [") {
            flush_group(&mut current, &mut current_group);
            if let Some(sec) = current.take()
                && !sec.groups.is_empty()
            {
                sections.push(sec);
            }
            let version = rest.split(']').next().unwrap_or("").trim().to_string();
            let date = rest
                .split_once("] - ")
                .map(|(_, d)| d.trim().to_string())
                .filter(|d| !d.is_empty());
            if !version.is_empty() {
                current = Some(ChangelogReleaseSection {
                    version,
                    date,
                    groups: Vec::new(),
                });
            }
        } else if let Some(heading) = trimmed.strip_prefix("### ") {
            flush_group(&mut current, &mut current_group);
            current_group = Some(ChangelogGroup {
                title: heading.trim().to_string(),
                items: Vec::new(),
            });
        } else if let Some(bullet) = trimmed.strip_prefix("- ") {
            let clean = bullet.replace("**", "").replace('`', "");
            if let Some(grp) = current_group.as_mut() {
                grp.items.push(clean);
            }
        }
    }

    flush_group(&mut current, &mut current_group);
    if let Some(sec) = current.take()
        && !sec.groups.is_empty()
    {
        sections.push(sec);
    }
    sections
}

/// Screen 10: In-App Altair Self-Updater & Release Changelog History.
pub fn render_changelog(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let source_md = state
        .remote_changelog
        .as_deref()
        .unwrap_or(BUNDLED_CHANGELOG);
    let sections = parse_changelog_sections(source_md);

    let v_check = view.clone();
    let v_dl = view.clone();
    let v_inst = view.clone();

    let header = div()
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().primary.opacity(0.4))
        .child(
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .child(altair_logo(44.0))
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("changelog-title")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!(
                                                    "Running Altair v{} ({})",
                                                    env!("CARGO_PKG_VERSION"),
                                                    altair_pm::current_altair_install_channel(
                                                        state.paths.is_portable,
                                                    )
                                                    .display_label(),
                                                )),
                                        ),
                                ),
                        )
                        .child(render_self_update_actions(
                            &state.self_update,
                            altair_pm::current_altair_install_channel(state.paths.is_portable),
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
                            Progress::new("self-update-prog")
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
                                .p_4()
                                .rounded(px(10.0))
                                .bg(cx.theme().secondary)
                                .child(
                                    v_flex()
                                        .gap_1p5()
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

    let body = v_flex()
        .gap_4()
        .children(sections.into_iter().map(|sec| {
                    let badge_text = sec
                        .date
                        .as_deref()
                        .map(|d| format!("v{} • {d}", sec.version))
                        .unwrap_or_else(|| format!("v{}", sec.version));
                    let is_current = sec.version == env!("CARGO_PKG_VERSION");

                    let card = if is_current {
                        let primary = cx.theme().primary;
                        div()
                            .id(SharedString::from(format!("chg-sec-{}", sec.version)))
                            .bg(cx.theme().popover)
                            .border_1()
                            .border_color(primary.opacity(0.45))
                            .hover(move |s| s.border_color(primary.opacity(0.75)).shadow_sm())
                    } else {
                        hover_card_div(SharedString::from(format!("chg-sec-{}", sec.version)), cx)
                    };
                    card
                        .p_5()
                        .rounded(px(12.0))
                        .child(
                            v_flex()
                                .gap_3()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_lg()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(badge_text),
                                                )
                                                .when(is_current, |this| {
                                                    this.child(badge_pill(
                                                        "Installed",
                                                        cx.theme().success,
                                                        cx.theme().success.opacity(0.16),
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
                                        _ => cx.theme().primary,
                                    };
                                    v_flex()
                                        .gap_1p5()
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

    sticky_page(header, body, cx).into_any_element()
}

fn render_self_update_actions(
    status: &SelfUpdateStatus,
    channel: altair_pm::AltairInstallChannel,
    v_check: Entity<AltairApp>,
    v_dl: Entity<AltairApp>,
    v_inst: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let is_scoop = channel == altair_pm::AltairInstallChannel::Scoop;
    match status {
        SelfUpdateStatus::Checking => h_flex().gap_2().child(
            Button::new("self-upd-checking")
                .outline()
                .loading(true)
                .label("Checking GitHub..."),
        ),
        SelfUpdateStatus::Available(rel) => {
            let rel_clone = rel.clone();
            h_flex()
                .gap_2()
                .child(badge_pill(
                    &format!("Update {} available", rel.tag_name),
                    cx.theme().accent,
                    cx.theme().accent.opacity(0.16),
                ))
                .child(if is_scoop {
                    Button::new("self-upd-scoop-relaunch")
                        .primary()
                        .icon(IconName::Rocket)
                        .label("Update via Scoop & Restart")
                        .tooltip("Exits Altair cleanly, runs `scoop update altair`, and relaunches")
                        .on_click(move |_, window, cx| {
                            v_inst.update(cx, |app, cx| {
                                app.apply_self_update_and_restart(window, cx)
                            });
                        })
                } else {
                    Button::new("self-upd-download")
                        .primary()
                        .icon(IconName::Download)
                        .label(format!("Download {}", rel.tag_name))
                        .on_click(move |_, _, cx| {
                            let r = rel_clone.clone();
                            v_dl.update(cx, |app, cx| app.start_self_update_download(r, cx));
                        })
                })
        }
        SelfUpdateStatus::Downloading { release, percent } => h_flex().gap_2().child(badge_pill(
            &format!("Downloading {} ({percent:.0}%)", release.tag_name),
            cx.theme().primary,
            cx.theme().primary.opacity(0.16),
        )),
        SelfUpdateStatus::ReadyToInstall { release, .. } => h_flex()
            .gap_2()
            .child(badge_pill(
                &format!("{} Verified (SHA-256)", release.tag_name),
                cx.theme().success,
                cx.theme().success.opacity(0.16),
            ))
            .child(
                Button::new("self-upd-install-restart")
                    .primary()
                    .icon(IconName::Rocket)
                    .label(format!("Install {} & Restart", release.tag_name))
                    .on_click(move |_, window, cx| {
                        v_inst.update(cx, |app, cx| app.apply_self_update_and_restart(window, cx));
                    }),
            ),
        SelfUpdateStatus::UpToDate => h_flex()
            .gap_2()
            .child(badge_pill(
                "Up to Date",
                cx.theme().success,
                cx.theme().success.opacity(0.16),
            ))
            .child(
                Button::new("self-upd-recheck")
                    .outline()
                    .small()
                    .icon(IconName::RefreshCw)
                    .label("Check for Updates")
                    .on_click(move |_, _, cx| {
                        v_check.update(cx, |app, cx| app.check_for_self_update(true, cx));
                    }),
            ),
        SelfUpdateStatus::Idle | SelfUpdateStatus::Failed(_) => h_flex().gap_2().child(
            Button::new("self-upd-check")
                .primary()
                .small()
                .icon(IconName::RefreshCw)
                .label("Check for Updates")
                .on_click(move |_, _, cx| {
                    v_check.update(cx, |app, cx| app.check_for_self_update(true, cx));
                }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_changelog_sections;

    #[test]
    fn parses_release_sections_and_skips_empty_unreleased() {
        let md = "# Changelog\n\n## [Unreleased]\n\n## [0.3.0] - 2026-12-02\n\n### Added\n- **Self Updater:** Verified SHA-256 updates.\n";
        let sections = parse_changelog_sections(md);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].version, "0.3.0");
        assert_eq!(sections[0].date.as_deref(), Some("2026-12-02"));
        assert_eq!(sections[0].groups[0].title, "Added");
        assert_eq!(
            sections[0].groups[0].items[0],
            "Self Updater: Verified SHA-256 updates."
        );
    }
}
