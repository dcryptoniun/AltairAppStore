use crate::app::AltairApp;
use crate::components::{animate_fade, badge_pill, loading_banner};
use crate::state::{AltairState, AppDetailTab, MediaSource};
use crate::toasts::ToastLevel;
use altair_core::{CatalogApp, PackageSourceKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 3: Detailed App View with Split Install options, Release Notes, Version Picker, and Gallery.
pub(super) fn render_detail_tab_body(
    state: &AltairState,
    app: &CatalogApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let card = div()
        .p_5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border);

    let tab_body = match state.detail_tab {
        AppDetailTab::Overview => card.child(
            v_flex()
                .gap_3()
                .child(div().text_sm().text_color(cx.theme().foreground).child(
                    if app.description.is_empty() {
                        app.summary.clone()
                    } else {
                        app.description.clone()
                    },
                ))
                                .when(!app.tags.is_empty(), |this| {
                    this.child(
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .children(app.tags.iter().map(|t| {
                                badge_pill(
                                    &format!("#{t}"),
                                    cx.theme().muted_foreground,
                                    cx.theme().secondary,
                                )
                            })),
                    )
                })
                .when_some(
                    app.sources.preferred(&state.settings.source_priority),
                    |this, (src, id)| {
                        let is_installed = state.find_installed_for_app(app).is_some();
                        let action = if is_installed {
                            match src {
                                PackageSourceKind::Winget => format!(
                                    "winget upgrade --id {id} --exact --silent --scope {}",
                                    state.settings.install_scope.as_winget_arg()
                                ),
                                PackageSourceKind::Scoop => format!("scoop update {id}"),
                                PackageSourceKind::Chocolatey => format!("choco upgrade {id} -y"),
                                _ => format!("{src}: {id}"),
                            }
                        } else {
                            match src {
                                PackageSourceKind::Winget => format!(
                                    "winget install --id {id} --exact --silent --scope {}",
                                    state.settings.install_scope.as_winget_arg()
                                ),
                                PackageSourceKind::Scoop => format!("scoop install {id}"),
                                PackageSourceKind::Chocolatey => format!("choco install {id} -y"),
                                _ => format!("{src}: {id}"),
                            }
                        };
                        let cmd_copy = action.clone();
                        let v_cli = view.clone();
                        this.child(
                            div()
                                .p_3()
                                .rounded(px(8.0))
                                .bg(cx.theme().secondary)
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("CLI Command Preview"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(action),
                                                ),
                                        )
                                        .child(
                                            Button::new("detail-copy-cli")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Copy)
                                                .label("Copy CLI")
                                                .tooltip("Copy exact package manager CLI command to clipboard")
                                                .on_click(move |_, _, cx| {
                                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                                        cmd_copy.clone(),
                                                    ));
                                                    v_cli.update(cx, |app, cx| {
                                                        app.push_toast(
                                                            None,
                                                            "Copied CLI command to clipboard",
                                                            Some(ToastLevel::Success),
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        ),
                                ),
                        )
                    },
                )
                .when(
                    state.loading_screenshots.as_deref() == Some(&app.slug),
                    |this| this.child(loading_banner("Fetching app screenshots...", cx)),
                )
                .when(
                    state.settings.auto_fetch_screenshots
                        || state.cached_screenshots.contains_key(&app.slug)
                        || !app.media.screenshots.is_empty(),
                    |this| {
                        let shots: Vec<MediaSource> = state
                            .cached_screenshots
                            .get(&app.slug)
                            .map(|paths| {
                                paths
                                    .iter()
                                    .filter(|p| p.is_file())
                                    .cloned()
                                    .map(MediaSource::File)
                                    .collect()
                            })
                            .filter(|v: &Vec<MediaSource>| !v.is_empty())
                            .unwrap_or_else(|| {
                                app.media
                                    .screenshots
                                    .iter()
                                    .cloned()
                                    .map(MediaSource::Url)
                                    .collect()
                            });
                        let app_for_refresh = app.clone();
                        let v_ref_shots = view.clone();
                        this.when(!shots.is_empty(), |inner| {
                            inner.child(
                                v_flex()
                                    .gap_2()
                                    .pt_2()
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Screenshots (click to open lightbox preview)"),
                                            )
                                            .child(
                                                Button::new("detail-refresh-shots")
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(IconName::RefreshCw)
                                                    .label("Refresh")
                                                    .on_click(move |_, _, cx| {
                                                        let a = app_for_refresh.clone();
                                                        v_ref_shots.update(cx, |this, cx| {
                                                            this.fetch_app_screenshots(&a, true, cx);
                                                        });
                                                    }),
                                            ),
                                    )
                                    .child(h_flex().gap_3().flex_wrap().children(
                                        shots.iter().enumerate().map(|(idx, src)| {
                                            let all_shots = shots.clone();
                                            let v_lb = view.clone();
                                            let thumb = match src {
                                                MediaSource::File(p) => img(p.clone()).size_full(),
                                                MediaSource::Url(u) => img(u.clone()).size_full(),
                                            };
                                            let primary = cx.theme().primary;
                                            div()
                                                .id(SharedString::from(format!("shot-{idx}")))
                                                .w(px(240.0))
                                                .h(px(148.0))
                                                .rounded(px(8.0))
                                                .overflow_hidden()
                                                .bg(rgba(0x0B0B_10FF))
                                                .border_1()
                                                .border_color(cx.theme().border)
                                                .cursor_pointer()
                                                .hover(move |s| {
                                                    s.border_color(primary.opacity(0.65))
                                                        .shadow_md()
                                                })
                                                .on_click(move |_, _, cx| {
                                                    let s = all_shots.clone();
                                                    v_lb.update(cx, |this, cx| {
                                                        this.state.lightbox_media = Some((s, idx));
                                                        cx.notify();
                                                    });
                                                })
                                                .child(thumb)
                                        }),
                                    )),
                            )
                        })
                    },
                ),
        ),
        AppDetailTab::WhatsNew => {
            if let Some(rel) = state.release_notes.get(&app.slug) {
                card.child(
                    v_flex()
                        .gap_3()
                        .child(
                            h_flex()
                                .justify_between()
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(format!(
                                            "{} ({})",
                                            rel.name.as_deref().unwrap_or(&rel.tag_name),
                                            rel.tag_name
                                        )),
                                )
                                .child(
                                    Button::new("rel-open")
                                        .ghost()
                                        .small()
                                        .icon(IconName::ExternalLink)
                                        .label("View on GitHub")
                                        .on_click({
                                            let url = rel.html_url.clone();
                                            move |_, _, cx| cx.open_url(&url)
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(
                                    rel.body
                                        .clone()
                                        .unwrap_or_else(|| "No release notes provided.".into()),
                                ),
                        ),
                )
            } else if state.loading_release.as_deref() == Some(&app.slug) {
                card.child(loading_banner(
                    "Fetching latest release notes from GitHub Releases...",
                    cx,
                ))
            } else if let Some(repo) = &app.sources.github_repo {
                let slug = app.slug.clone();
                let r = repo.clone();
                card.child(
                    h_flex()
                        .justify_between()
                        .child("Release notes available from GitHub Releases.")
                        .child(
                            Button::new("fetch-rel")
                                .primary()
                                .small()
                                .label("Load Release Notes")
                                .on_click(move |_, _, cx| {
                                    let s = slug.clone();
                                    let repo = r.clone();
                                    view.update(cx, |this, cx| {
                                        this.fetch_release_notes_if_needed(&s, &repo, cx)
                                    });
                                }),
                        ),
                )
            } else {
                card.child("No GitHub Releases repository linked for this package.")
            }
        }
        AppDetailTab::Sources => card.child(
            v_flex()
                .gap_3()
                .child(source_row(
                    app,
                    PackageSourceKind::Winget,
                    app.sources.winget.as_deref(),
                    view.clone(),
                    cx,
                ))
                .child(source_row(
                    app,
                    PackageSourceKind::Scoop,
                    app.sources.scoop.as_deref(),
                    view.clone(),
                    cx,
                ))
                .child(source_row(
                    app,
                    PackageSourceKind::Chocolatey,
                    app.sources.choco.as_deref(),
                    view.clone(),
                    cx,
                ))
                .child(source_row(
                    app,
                    PackageSourceKind::GitHub,
                    app.sources.github_repo.as_deref(),
                    view,
                    cx,
                )),
        ),
        AppDetailTab::Specs => card.child(
            v_flex()
                .gap_2()
                .child(spec_line("Canonical Slug", &app.slug, cx))
                .child(spec_line("Installer Type", &app.installer_type, cx))
                .child(spec_line(
                    "Self-Updating",
                    if app.self_updating {
                        "Yes (auto-ignore updates recommended)"
                    } else {
                        "No"
                    },
                    cx,
                ))
                .child(spec_line(
                    "Requires Admin",
                    if app.no_admin_required {
                        "No (User Scope)"
                    } else {
                        "May prompt UAC"
                    },
                    cx,
                ))
                .child(spec_line(
                    "Silent Command",
                    &format!(
                        "winget install --id {} --exact --silent",
                        app.sources.winget.as_deref().unwrap_or(&app.slug)
                    ),
                    cx,
                )),
        ),
    };
    animate_fade(
        format!("det-tab-{}-{:?}", app.slug, state.detail_tab),
        state.effective_reduced_motion(),
        tab_body,
    )
}

fn source_row(
    app: &CatalogApp,
    kind: PackageSourceKind,
    id: Option<&str>,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let can_install = id.is_some()
        && matches!(
            kind,
            PackageSourceKind::Winget | PackageSourceKind::Scoop | PackageSourceKind::Chocolatey
        );
    let pkg_id = id.map(str::to_string);
    let app_clone = app.clone();

    let primary = cx.theme().primary;
    let elevated = cx.theme().secondary;
    h_flex()
        .id(SharedString::from(format!("src-row-{kind:?}")))
        .justify_between()
        .items_center()
        .p_3()
        .rounded(px(8.0))
        .bg(elevated)
        .border_1()
        .border_color(cx.theme().border.opacity(0.6))
        .hover(move |s| s.border_color(primary.opacity(0.45)).shadow_sm())
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(cx.theme().foreground)
                        .child(kind.display_name()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(id.unwrap_or("Not configured").to_string()),
                ),
        )
        .when(can_install, |this| {
            let pid = pkg_id.unwrap_or_default();
            let a = app_clone.clone();
            this.child(
                Button::new(SharedString::from(format!("src-inst-{kind:?}")))
                    .outline()
                    .xsmall()
                    .icon(IconName::Download)
                    .label(format!("Install via {}", kind.display_name()))
                    .on_click(move |_, window, cx| {
                        let pkg = pid.clone();
                        let app_ref = a.clone();
                        view.update(cx, |this, cx| {
                            this.enqueue_install_from_source(&app_ref, kind, pkg, window, cx);
                        });
                    }),
            )
        })
}

fn spec_line(label: &str, val: &str, cx: &App) -> Div {
    h_flex()
        .justify_between()
        .py_1()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(cx.theme().foreground)
                .child(if val.is_empty() { "—" } else { val }.to_string()),
        )
}
