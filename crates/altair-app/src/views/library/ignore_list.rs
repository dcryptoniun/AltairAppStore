use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill, filter_chip_with_hint,
    installed_app_icon_with_cache,
};
use crate::state::{AltairState, IgnoreListFilter, LibraryFilter};
use altair_core::PackageSourceKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Resolves display metadata (name, source label, icon path, catalog slug) for an excluded package ID.
fn resolve_exclusion_meta<'a>(
    state: &'a AltairState,
    pkg_id: &str,
) -> (
    String,
    Option<PackageSourceKind>,
    Option<&'a std::path::Path>,
    Option<String>,
    Option<&'a altair_core::InstalledApp>,
) {
    if let Some(inst) = state.find_installed_by_package_id(pkg_id) {
        let icon_path = inst
            .catalog_slug
            .as_deref()
            .and_then(|slug| state.icon_paths.get(slug))
            .map(|p| p.as_path());
        return (
            inst.name.clone(),
            Some(inst.effective_update_source()),
            icon_path,
            inst.catalog_slug.clone(),
            Some(inst),
        );
    }

    if let Some(cat) = state.curated_apps.iter().find(|a| {
        [
            a.sources.winget.as_deref(),
            a.sources.scoop.as_deref(),
            a.sources.choco.as_deref(),
            a.sources.github_repo.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|id| id.eq_ignore_ascii_case(pkg_id))
    }) {
        let src = if cat
            .sources
            .winget
            .as_deref()
            .is_some_and(|w| w.eq_ignore_ascii_case(pkg_id))
        {
            Some(PackageSourceKind::Winget)
        } else if cat
            .sources
            .scoop
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case(pkg_id))
        {
            Some(PackageSourceKind::Scoop)
        } else if cat
            .sources
            .choco
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case(pkg_id))
        {
            Some(PackageSourceKind::Chocolatey)
        } else if cat
            .sources
            .github_repo
            .as_deref()
            .is_some_and(|g| g.eq_ignore_ascii_case(pkg_id))
        {
            Some(PackageSourceKind::GitHub)
        } else {
            None
        };
        let icon_path = state.icon_paths.get(&cat.slug).map(|p| p.as_path());
        return (
            cat.name.clone(),
            src,
            icon_path,
            Some(cat.slug.clone()),
            None,
        );
    }

    (pkg_id.to_string(), None, None, None, None)
}

fn contains_icase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let hay = haystack.as_bytes();
    let nd = needle.as_bytes();
    if hay.len() < nd.len() {
        return false;
    }
    hay.windows(nd.len()).any(|w| w.eq_ignore_ascii_case(nd))
}

/// Canonical Ignore List & Update Exclusions center rendered inside Library.
pub(super) fn render_ignore_list_body(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let ignored = &state.settings.ignored_packages;
    let skipped = &state.settings.skipped_versions;
    let total = ignored.len() + skipped.len();
    let pinned_count = state.settings.pinned_packages.len();
    let query = state.search_text.trim();
    let active_subfilter = state.ignore_list_filter;

    let matching_ignored: Vec<(usize, &String)> = ignored
        .iter()
        .enumerate()
        .filter(|(_, pkg_id)| {
            if query.is_empty() {
                return true;
            }
            let (name, src, _, _, _) = resolve_exclusion_meta(state, pkg_id);
            contains_icase(&name, query)
                || contains_icase(pkg_id, query)
                || src.is_some_and(|s| contains_icase(s.display_name(), query))
        })
        .collect();

    let matching_skipped: Vec<(usize, &(String, String))> = skipped
        .iter()
        .enumerate()
        .filter(|(_, (pkg_id, ver))| {
            if query.is_empty() {
                return true;
            }
            let (name, src, _, _, _) = resolve_exclusion_meta(state, pkg_id);
            contains_icase(&name, query)
                || contains_icase(pkg_id, query)
                || contains_icase(ver, query)
                || src.is_some_and(|s| contains_icase(s.display_name(), query))
        })
        .collect();

    let v_pinned = view.clone();
    let v_clear_all = view.clone();
    let v_flt_all = view.clone();
    let v_flt_ign = view.clone();
    let v_flt_skip = view.clone();

    let show_ignored_section = matches!(
        active_subfilter,
        IgnoreListFilter::All | IgnoreListFilter::IgnoredApps
    ) && total > 0;
    let show_skipped_section = matches!(
        active_subfilter,
        IgnoreListFilter::All | IgnoreListFilter::SkippedVersions
    ) && total > 0;
    let show_single_empty = total == 0 && active_subfilter == IgnoreListFilter::All;
    let show_filtered_section_ignored = active_subfilter == IgnoreListFilter::IgnoredApps;
    let show_filtered_section_skipped = active_subfilter == IgnoreListFilter::SkippedVersions;

    v_flex()
        .gap_4()
        .w_full()
        // Policy overview & controls card
        .child(
            div()
                .p_4()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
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
                                        .gap_0p5()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Update Exclusions & Ignore List"),
                                                )
                                                .child(badge_pill(
                                                    &format!("{total}"),
                                                    if total > 0 {
                                                        cx.theme().warning
                                                    } else {
                                                        cx.theme().muted_foreground
                                                    },
                                                    if total > 0 {
                                                        cx.theme().warning.opacity(0.16)
                                                    } else {
                                                        cx.theme().secondary
                                                    },
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("Canonical center for ignored applications and skipped versions. Use the top search bar to filter exclusions."),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .when(pinned_count > 0, |this| {
                                            this.child(
                                                Button::new("lib-ign-view-pinned")
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::Bookmark)
                                                    .label(format!("Version Pinned ({pinned_count})"))
                                                    .tooltip("Switch to Library → Version Pinned to inspect held versions")
                                                    .on_click(move |_, _, cx| {
                                                        v_pinned.update(cx, |app, cx| {
                                                            app.state.library_filter =
                                                                LibraryFilter::Pinned;
                                                            cx.notify();
                                                        });
                                                    }),
                                            )
                                        })
                                        .when(total > 0, |this| {
                                            this.child(
                                                Button::new("lib-ign-restore-all")
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::RotateCcw)
                                                    .label("Restore All")
                                                    .tooltip("Remove all ignored apps and skipped versions")
                                                    .on_click(move |_, _, cx| {
                                                        v_clear_all.update(cx, |app, cx| {
                                                            app.clear_all_ignored_and_skipped(cx);
                                                        });
                                                    }),
                                            )
                                        }),
                                ),
                        )
                        // Policy distinction guide (Ignore vs Skip Version vs Pin Version) — equal-height 3-column grid
                        .child(
                            div()
                                .grid()
                                .grid_cols(3)
                                .gap_2()
                                .w_full()
                                .children([
                                    (
                                        "Ignore",
                                        "Hides all future updates for an app from Updates and notifications.",
                                        cx.theme().warning,
                                    ),
                                    (
                                        "Skip Version",
                                        "Skips only one specific release; newer versions will still appear.",
                                        cx.theme().primary,
                                    ),
                                    (
                                        "Pin Version",
                                        "Locks your current version to pause automatic updates (managed in Version Pinned).",
                                        cx.theme().accent,
                                    ),
                                ].into_iter().map(|(title, desc, color)| {
                                    div()
                                        .w_full()
                                        .h_full()
                                        .min_w_0()
                                        .px_3()
                                        .py_2p5()
                                        .rounded(px(8.0))
                                        .bg(cx.theme().secondary.opacity(0.65))
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .child(
                                            v_flex()
                                                .h_full()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(color)
                                                        .child(title),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(desc),
                                                ),
                                        )
                                })),
                        )
                        // Sub-filter pills
                        .child(
                            h_flex()
                                .gap_1p5()
                                .flex_wrap()
                                .child(filter_chip_with_hint(
                                    "ign-flt-all",
                                    &format!("All Exclusions ({total})"),
                                    active_subfilter == IgnoreListFilter::All,
                                    None,
                                    Some("Show both ignored applications and skipped versions"),
                                    cx,
                                    move |_, cx| {
                                        v_flt_all.update(cx, |app, cx| {
                                            app.state.ignore_list_filter = IgnoreListFilter::All;
                                            cx.notify();
                                        });
                                    },
                                ))
                                .child(filter_chip_with_hint(
                                    "ign-flt-apps",
                                    &format!("Ignored Apps ({})", ignored.len()),
                                    active_subfilter == IgnoreListFilter::IgnoredApps,
                                    None,
                                    Some("Show only applications excluded from all future updates"),
                                    cx,
                                    move |_, cx| {
                                        v_flt_ign.update(cx, |app, cx| {
                                            app.state.ignore_list_filter =
                                                IgnoreListFilter::IgnoredApps;
                                            cx.notify();
                                        });
                                    },
                                ))
                                .child(filter_chip_with_hint(
                                    "ign-flt-skipped",
                                    &format!("Skipped Versions ({})", skipped.len()),
                                    active_subfilter == IgnoreListFilter::SkippedVersions,
                                    None,
                                    Some("Show only version-specific skips"),
                                    cx,
                                    move |_, cx| {
                                        v_flt_skip.update(cx, |app, cx| {
                                            app.state.ignore_list_filter =
                                                IgnoreListFilter::SkippedVersions;
                                            cx.notify();
                                        });
                                    },
                                )),
                        ),
                ),
        )
        // Empty state when no exclusions exist at all
        .when(show_single_empty, |this| {
            this.child(
                EmptyState::new(
                    "ign-overview-empty",
                    IconName::Archive,
                    state.t("empty-ignore-overview-title"),
                    state.t("empty-ignore-overview-desc"),
                )
                .variant(EmptyStateVariant::Compact)
                .tone(EmptyStateTone::Neutral)
                .reduced_motion(state.effective_reduced_motion())
                .render(cx),
            )
        })
        // Section 1: Ignored Applications
        .when(show_ignored_section || show_filtered_section_ignored, |this| {
            this.child(
                div()
                    .p_4()
                    .rounded(px(12.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        v_flex()
                            .gap_2p5()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .child(
                                                h_flex()
                                                    .gap_2()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_semibold()
                                                            .text_color(cx.theme().foreground)
                                                            .child("Ignored Applications"),
                                                    )
                                                    .child(badge_pill(
                                                        &format!("{}", matching_ignored.len()),
                                                        cx.theme().warning,
                                                        cx.theme().warning.opacity(0.16),
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Applications excluded from future update prompts and the Updates list."),
                                            ),
                                    ),
                            )
                            .child(if matching_ignored.is_empty() {
                                EmptyState::new(
                                    "ign-apps-empty",
                                    if ignored.is_empty() {
                                        IconName::Archive
                                    } else {
                                        IconName::SearchX
                                    },
                                    if ignored.is_empty() {
                                        state.t("empty-ignore-apps-title")
                                    } else {
                                        state.t("empty-ignore-apps-filtered-title")
                                    },
                                    if ignored.is_empty() {
                                        state.t("empty-ignore-apps-desc")
                                    } else {
                                        state.t("empty-ignore-search-desc")
                                    },
                                )
                                .variant(EmptyStateVariant::Compact)
                                .tone(EmptyStateTone::Neutral)
                                .reduced_motion(state.effective_reduced_motion())
                                .render(cx)
                            } else {
                                v_flex()
                                    .gap_2()
                                    .children(matching_ignored.into_iter().map(|(idx, pkg_id)| {
                                        let (display_name, src, icon_path, catalog_slug, inst) =
                                            resolve_exclusion_meta(state, pkg_id);
                                        let detail_meta = match inst {
                                            Some(i) => match i.available_version.as_deref() {
                                                Some(avail)
                                                    if !avail.is_empty()
                                                        && avail != i.installed_version =>
                                                {
                                                    let inst_v =
                                                        altair_core::normalize_display_version(
                                                            &i.installed_version,
                                                        );
                                                    let avail_v =
                                                        altair_core::normalize_display_version(
                                                            avail,
                                                        );
                                                    format!("{pkg_id} • v{inst_v} → v{avail_v} available")
                                                }
                                                _ if !i.installed_version.is_empty() => {
                                                    let inst_v =
                                                        altair_core::normalize_display_version(
                                                            &i.installed_version,
                                                        );
                                                    format!("{pkg_id} • v{inst_v} installed")
                                                }
                                                _ => pkg_id.clone(),
                                            },
                                            None => pkg_id.clone(),
                                        };
                                        let pkg_restore = pkg_id.clone();
                                        let v_restore = view.clone();
                                        let v_det = view.clone();
                                        let inst_cloned = inst.cloned();

                                        div()
                                            .px_3()
                                            .py_2p5()
                                            .rounded(px(8.0))
                                            .bg(cx.theme().secondary)
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .gap_2p5()
                                                    .child(
                                                        h_flex()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .gap_2p5()
                                                            .items_center()
                                                            .child(installed_app_icon_with_cache(
                                                                &display_name,
                                                                icon_path,
                                                                30.0,
                                                            ))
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
                                                                                    .truncate()
                                                                                    .child(display_name),
                                                                            )
                                                                            .child(badge_pill(
                                                                                "Ignored (All Updates)",
                                                                                cx.theme().warning,
                                                                                cx.theme().warning.opacity(0.16),
                                                                            ))
                                                                            .when_some(src, |b, s| {
                                                                                b.child(badge_pill(
                                                                                    s.display_name(),
                                                                                    cx.theme().muted_foreground,
                                                                                    cx.theme().popover,
                                                                                ))
                                                                            })
                                                                            .when(inst.is_none(), |b| {
                                                                                b.child(badge_pill(
                                                                                    "Not installed",
                                                                                    cx.theme().muted_foreground,
                                                                                    cx.theme().popover,
                                                                                ))
                                                                            }),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(cx.theme().muted_foreground)
                                                                            .truncate()
                                                                            .child(detail_meta),
                                                                    ),
                                                            ),
                                                    )
                                                    .child(
                                                        h_flex()
                                                            .gap_1p5()
                                                            .flex_shrink_0()
                                                            .when(
                                                                inst_cloned.is_some()
                                                                    || catalog_slug.is_some(),
                                                                |b| {
                                                                    let slug = catalog_slug.clone();
                                                                    b.child(
                                                                        Button::new(SharedString::from(
                                                                            format!("lib-ign-det-{idx}"),
                                                                        ))
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("Details")
                                                                        .tooltip("Open App Detail page")
                                                                        .on_click(move |_, _, cx| {
                                                                            let inst_opt = inst_cloned.clone();
                                                                            let s_opt = slug.clone();
                                                                            v_det.update(cx, |app, cx| {
                                                                                if let Some(inst) = inst_opt {
                                                                                    app.open_installed_app_detail(&inst, cx);
                                                                                } else if let Some(s) = s_opt {
                                                                                    app.open_app_detail(&s, cx);
                                                                                }
                                                                            });
                                                                        }),
                                                                    )
                                                                },
                                                            )
                                                            .child(
                                                                Button::new(SharedString::from(
                                                                    format!("lib-ign-restore-{idx}"),
                                                                ))
                                                                .outline()
                                                                .xsmall()
                                                                .icon(IconName::RotateCcw)
                                                                .label("Restore")
                                                                .tooltip("Re-enable update notifications and Updates visibility")
                                                                .on_click(move |_, _, cx| {
                                                                    let p = pkg_restore.clone();
                                                                    v_restore.update(cx, |app, cx| {
                                                                        app.unignore_package(&p, cx);
                                                                    });
                                                                }),
                                                            ),
                                                    ),
                                            )
                                    }))
                                    .into_any_element()
                            }),
                    ),
            )
        })
        // Section 2: Skipped Versions
        .when(show_skipped_section || show_filtered_section_skipped, |this| {
            this.child(
                div()
                    .p_4()
                    .rounded(px(12.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        v_flex()
                            .gap_2p5()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .child(
                                                h_flex()
                                                    .gap_2()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_semibold()
                                                            .text_color(cx.theme().foreground)
                                                            .child("Skipped Versions"),
                                                    )
                                                    .child(badge_pill(
                                                        &format!("{}", matching_skipped.len()),
                                                        cx.theme().primary,
                                                        cx.theme().primary.opacity(0.14),
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Specific versions skipped by you; newer releases will automatically surface in Updates."),
                                            ),
                                    ),
                            )
                            .child(if matching_skipped.is_empty() {
                                EmptyState::new(
                                    "ign-skip-empty",
                                    if skipped.is_empty() {
                                        IconName::Ban
                                    } else {
                                        IconName::SearchX
                                    },
                                    if skipped.is_empty() {
                                        state.t("empty-ignore-skipped-title")
                                    } else {
                                        state.t("empty-ignore-skipped-filtered-title")
                                    },
                                    if skipped.is_empty() {
                                        state.t("empty-ignore-skipped-desc")
                                    } else {
                                        state.t("empty-ignore-search-desc")
                                    },
                                )
                                .variant(EmptyStateVariant::Compact)
                                .tone(EmptyStateTone::Neutral)
                                .reduced_motion(state.effective_reduced_motion())
                                .render(cx)
                            } else {
                                v_flex()
                                    .gap_2()
                                    .children(matching_skipped.into_iter().map(|(idx, (pkg_id, ver))| {
                                        let (display_name, src, icon_path, catalog_slug, inst) =
                                            resolve_exclusion_meta(state, pkg_id);
                                        let detail_meta = match inst {
                                            Some(i) if !i.installed_version.is_empty() => {
                                                let inst_v =
                                                    altair_core::normalize_display_version(
                                                        &i.installed_version,
                                                    );
                                                format!("{pkg_id} • v{inst_v} installed")
                                            }
                                            _ => pkg_id.clone(),
                                        };
                                        let skipped_disp =
                                            altair_core::normalize_display_version(ver);
                                        let pkg_clear = pkg_id.clone();
                                        let ver_clear = ver.clone();
                                        let v_clear = view.clone();
                                        let v_det = view.clone();
                                        let inst_cloned = inst.cloned();

                                        div()
                                            .px_3()
                                            .py_2p5()
                                            .rounded(px(8.0))
                                            .bg(cx.theme().secondary)
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .gap_2p5()
                                                    .child(
                                                        h_flex()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .gap_2p5()
                                                            .items_center()
                                                            .child(installed_app_icon_with_cache(
                                                                &display_name,
                                                                icon_path,
                                                                30.0,
                                                            ))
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
                                                                                    .truncate()
                                                                                    .child(display_name),
                                                                            )
                                                                            .child(badge_pill(
                                                                                &format!("Skipped v{skipped_disp}"),
                                                                                cx.theme().primary,
                                                                                cx.theme().primary.opacity(0.14),
                                                                            ))
                                                                            .when_some(src, |b, s| {
                                                                                b.child(badge_pill(
                                                                                    s.display_name(),
                                                                                    cx.theme().muted_foreground,
                                                                                    cx.theme().popover,
                                                                                ))
                                                                            })
                                                                            .when(inst.is_none(), |b| {
                                                                                b.child(badge_pill(
                                                                                    "Not installed",
                                                                                    cx.theme().muted_foreground,
                                                                                    cx.theme().popover,
                                                                                ))
                                                                            }),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(cx.theme().muted_foreground)
                                                                            .truncate()
                                                                            .child(detail_meta),
                                                                    ),
                                                            ),
                                                    )
                                                    .child(
                                                        h_flex()
                                                            .gap_1p5()
                                                            .flex_shrink_0()
                                                            .when(
                                                                inst_cloned.is_some()
                                                                    || catalog_slug.is_some(),
                                                                |b| {
                                                                    let slug = catalog_slug.clone();
                                                                    b.child(
                                                                        Button::new(SharedString::from(
                                                                            format!("lib-skip-det-{idx}"),
                                                                        ))
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("Details")
                                                                        .tooltip("Open App Detail page")
                                                                        .on_click(move |_, _, cx| {
                                                                            let inst_opt = inst_cloned.clone();
                                                                            let s_opt = slug.clone();
                                                                            v_det.update(cx, |app, cx| {
                                                                                if let Some(inst) = inst_opt {
                                                                                    app.open_installed_app_detail(&inst, cx);
                                                                                } else if let Some(s) = s_opt {
                                                                                    app.open_app_detail(&s, cx);
                                                                                }
                                                                            });
                                                                        }),
                                                                    )
                                                                },
                                                            )
                                                            .child(
                                                                Button::new(SharedString::from(
                                                                    format!("lib-skip-clear-{idx}"),
                                                                ))
                                                                .outline()
                                                                .xsmall()
                                                                .icon(IconName::RotateCcw)
                                                                .label("Restore")
                                                                .tooltip("Clear this skipped version so it reappears in Updates")
                                                                .on_click(move |_, _, cx| {
                                                                    let p = pkg_clear.clone();
                                                                    let v = ver_clear.clone();
                                                                    v_clear.update(cx, |app, cx| {
                                                                        app.unskip_version(&p, &v, cx);
                                                                    });
                                                                }),
                                                            ),
                                                    ),
                                            )
                                    }))
                                    .into_any_element()
                            }),
                    ),
            )
        })
}
