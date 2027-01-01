use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::{AltairState, SelfUpdateStatus};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::*;

pub(crate) const BUNDLED_CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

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

pub(crate) fn render_self_update_actions(
    state: &AltairState,
    channel: altair_pm::AltairInstallChannel,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Div {
    let status = &state.self_update;
    let pending_after_queue = state.pending_self_update_after_queue;
    let active_queue_count = state.active_queue_count();
    let is_scoop = channel == altair_pm::AltairInstallChannel::Scoop;
    let deferred = pending_after_queue && active_queue_count > 0;
    let v_check = view.clone();
    let v_dl = view.clone();
    let v_inst = view.clone();
    match status {
        SelfUpdateStatus::Checking => h_flex().gap_2().child(
            Button::new("self-upd-checking")
                .outline()
                .loading(true)
                .label(state.t("self-upd-checking")),
        ),
        SelfUpdateStatus::Available(rel) => {
            let rel_clone = rel.clone();
            let avail_label = state.tf(
                "self-upd-available",
                &[("tag", altair_core::FluentValue::from(rel.tag_name.as_str()))],
            );
            let dl_label = state.tf(
                "self-upd-download",
                &[("tag", altair_core::FluentValue::from(rel.tag_name.as_str()))],
            );
            h_flex()
                .gap_2()
                .child(badge_pill(
                    &avail_label,
                    cx.theme().accent,
                    cx.theme().accent.opacity(0.16),
                ))
                .child(if is_scoop && deferred {
                    Button::new("self-upd-cancel-defer")
                        .outline()
                        .icon(IconName::X)
                        .label(format!("Cancel Auto-Restart ({active_queue_count} queued)"))
                        .on_click(move |_, _, cx| {
                            v_inst.update(cx, |app, cx| app.cancel_deferred_self_update(cx));
                        })
                } else if is_scoop {
                    let scoop_pkg = altair_pm::current_scoop_altair_package();
                    Button::new("self-upd-scoop-relaunch")
                        .primary()
                        .icon(IconName::Rocket)
                        .label(if active_queue_count > 0 {
                            format!("Queue Scoop Update ({active_queue_count} active)")
                        } else {
                            state.t("self-upd-scoop-restart")
                        })
                        .tooltip(format!(
                            "Exits Altair cleanly after queue finishes, runs `scoop update {scoop_pkg}`, and relaunches"
                        ))
                        .on_click(move |_, window, cx| {
                            v_inst.update(cx, |app, cx| {
                                app.apply_self_update_and_restart(window, cx)
                            });
                        })
                } else {
                    Button::new("self-upd-download")
                        .primary()
                        .icon(IconName::Download)
                        .label(dl_label)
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
                &if deferred {
                    format!("{} Queued ({active_queue_count} active)", release.tag_name)
                } else {
                    format!("{} Verified (SHA-256)", release.tag_name)
                },
                cx.theme().success,
                cx.theme().success.opacity(0.16),
            ))
            .child(if deferred {
                Button::new("self-upd-cancel-restart")
                    .outline()
                    .icon(IconName::X)
                    .label("Cancel Auto-Restart")
                    .on_click(move |_, _, cx| {
                        v_inst.update(cx, |app, cx| app.cancel_deferred_self_update(cx));
                    })
            } else {
                Button::new("self-upd-install-restart")
                    .primary()
                    .icon(IconName::Rocket)
                    .label(if active_queue_count > 0 {
                        format!("Queue Restart ({})", release.tag_name)
                    } else {
                        format!("Install {} & Restart", release.tag_name)
                    })
                    .on_click(move |_, window, cx| {
                        v_inst.update(cx, |app, cx| app.apply_self_update_and_restart(window, cx));
                    })
            }),
        SelfUpdateStatus::UpToDate => h_flex()
            .gap_2()
            .child(badge_pill(
                &state.t("self-upd-up-to-date"),
                cx.theme().success,
                cx.theme().success.opacity(0.16),
            ))
            .child(
                Button::new("self-upd-recheck")
                    .outline()
                    .small()
                    .icon(IconName::RefreshCw)
                    .label(state.t("self-upd-check"))
                    .on_click(move |_, _, cx| {
                        v_check.update(cx, |app, cx| app.check_for_self_update(true, cx));
                    }),
            ),
        SelfUpdateStatus::Idle | SelfUpdateStatus::Failed(_) => h_flex().gap_2().child(
            Button::new("self-upd-check")
                .primary()
                .small()
                .icon(IconName::RefreshCw)
                .label(state.t("self-upd-check"))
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

    #[test]
    fn parses_highlights_and_contributors_sections() {
        let md = "# Changelog\n\n## [Unreleased]\n\n## [0.7.1] - 2026-12-28\n\n### Highlights\n- **Ukrainian (`uk-UA`) localization** by @VoronUA1 (#77).\n\n### Contributors\n- @VoronUA1\n";
        let sections = parse_changelog_sections(md);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].version, "0.7.1");
        assert_eq!(sections[0].groups.len(), 2);
        assert_eq!(sections[0].groups[0].title, "Highlights");
        assert_eq!(
            sections[0].groups[0].items[0],
            "Ukrainian (uk-UA) localization by @VoronUA1 (#77)."
        );
        assert_eq!(sections[0].groups[1].title, "Contributors");
        assert_eq!(sections[0].groups[1].items[0], "@VoronUA1");
    }
}
