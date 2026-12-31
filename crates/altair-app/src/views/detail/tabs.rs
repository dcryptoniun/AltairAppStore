use crate::app::AltairApp;
use crate::components::{badge_pill, loading_banner};
use crate::state::{AppDetailTab, MediaSource};
use crate::toasts::ToastLevel;
use altair_core::{CatalogApp, InstalledApp, PackageSourceKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 3: Detailed App View with Split Install options, Release Notes, Version Picker, and Gallery.
pub(super) fn render_detail_tab_body(
    app_root: &AltairApp,
    app: &CatalogApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let card = div()
        .p_5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border);

    let fetched_desc = state.fetched_descriptions.get(&app.slug);
    let readme_desc = state.readme_descriptions.get(&app.slug);
    let discovered_repo = state.effective_github_repo_for(app);
    let is_sparse_builtin = app.description.is_empty()
        || app.description == app.summary
        || app.description.starts_with("Version ");
    let primary_desc = if !is_sparse_builtin {
        app.description.clone()
    } else if let Some(d) = fetched_desc {
        d.clone()
    } else if !app.description.is_empty() {
        app.description.clone()
    } else {
        app.summary.clone()
    };

    let tab_body = match state.detail_tab {
        AppDetailTab::Overview => card.child(
            v_flex()
                .gap_3()
                .child(div().text_sm().text_color(cx.theme().foreground).child(primary_desc.clone()))
                .when(
                    state.loading_descriptions.contains(&app.slug)
                        && readme_desc.is_none()
                        && (is_sparse_builtin || fetched_desc.is_none()),
                    |this| this.child(loading_banner("Fetching app description & README...", cx)),
                )
                .when_some(
                    readme_desc.or_else(|| {
                        fetched_desc.filter(|d| d.as_str() != primary_desc.as_str())
                    }),
                    |this, extra_desc| {
                        let from_readme = readme_desc.is_some();
                        let repo_link = discovered_repo.clone();
                        this.child(
                            div()
                                .p_3()
                                .rounded(px(8.0))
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
                                                .gap_2()
                                                .child(badge_pill(
                                                    if from_readme {
                                                        "From GitHub README"
                                                    } else {
                                                        "Package Description"
                                                    },
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.14),
                                                ))
                                                .when_some(repo_link, |row, repo| {
                                                    let url = format!("https://github.com/{repo}");
                                                    row.child(
                                                        Button::new("detail-readme-open-gh")
                                                            .outline()
                                                            .xsmall()
                                                            .icon(IconName::ExternalLink)
                                                            .label(repo)
                                                            .on_click(move |_, _, cx| {
                                                                cx.open_url(&url);
                                                            }),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .child(extra_desc.clone()),
                                        ),
                                ),
                        )
                    },
                )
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
                    state
                        .find_installed_for_app(app)
                        .map(|inst| (inst.source, inst.effective_package_id().to_string(), true))
                        .or_else(|| {
                            state
                                .resolve_install_source_for_app(app, false)
                                .map(|(src, id)| (src, id, false))
                        }),
                    |this, (src, id, is_installed)| {
                        let action = if is_installed {
                            match src {
                                PackageSourceKind::Winget => format!(
                                    "winget upgrade --id {id} --exact --silent --scope {}",
                                    state.settings.install_scope.as_winget_arg()
                                ),
                                PackageSourceKind::MsStore => {
                                    if altair_pm::is_msix_package_id(&id) {
                                        format!("winget upgrade --id {id} --exact --silent")
                                    } else {
                                        format!(
                                            "winget upgrade --id {id} --exact --source msstore --silent"
                                        )
                                    }
                                }
                                PackageSourceKind::Scoop => format!("scoop update {id}"),
                                PackageSourceKind::Chocolatey => format!("choco upgrade {id} -y"),
                                PackageSourceKind::GitHub => format!(
                                    "Download & install update from github.com/{id}/releases"
                                ),
                                PackageSourceKind::Cargo => format!("cargo install {id} --locked"),
                                PackageSourceKind::PowerShellGallery => {
                                    format!("Update-PSResource -Name {id}")
                                }
                                PackageSourceKind::Bun => format!("bun update -g {id}"),
                                PackageSourceKind::Pip => format!("pip install --upgrade {id}"),
                                PackageSourceKind::Vcpkg => {
                                    format!("vcpkg upgrade {id} --no-dry-run")
                                }
                                _ => format!("{src}: {id}"),
                            }
                        } else {
                            match src {
                                PackageSourceKind::Winget => format!(
                                    "winget install --id {id} --exact --silent --scope {}",
                                    state.settings.install_scope.as_winget_arg()
                                ),
                                PackageSourceKind::MsStore => format!(
                                    "winget install --id {id} --exact --source msstore --silent"
                                ),
                                PackageSourceKind::Scoop => format!("scoop install {id}"),
                                PackageSourceKind::Chocolatey => format!("choco install {id} -y"),
                                PackageSourceKind::GitHub => format!(
                                    "Download & install release asset from github.com/{id}/releases"
                                ),
                                PackageSourceKind::Npm => format!("npm install -g {id}"),
                                PackageSourceKind::Pipx => format!("pipx install {id}"),
                                PackageSourceKind::UvTool => format!("uv tool install {id}"),
                                PackageSourceKind::DotNet => {
                                    format!("dotnet tool install --global {id}")
                                }
                                PackageSourceKind::Cargo => format!("cargo install {id} --locked"),
                                PackageSourceKind::PowerShellGallery => {
                                    format!("Install-PSResource -Name {id} -Scope CurrentUser")
                                }
                                PackageSourceKind::Bun => format!("bun add -g {id}"),
                                PackageSourceKind::Pip => format!("pip install {id}"),
                                PackageSourceKind::Vcpkg => format!("vcpkg install {id}"),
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
                                                    .outline()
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
                                        .outline()
                                        .small()
                                        .icon(IconName::ExternalLink)
                                        .label("View on GitHub")
                                        .on_click({
                                            let url = rel.html_url.clone();
                                            move |_, _, cx| {
                                                if let Some(safe) =
                                                    crate::media::validate_external_open_url(&url)
                                                {
                                                    cx.open_url(&safe);
                                                }
                                            }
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
            } else if let Some(err) = state.release_notes_errors.get(&app.slug) {
                let retry_btn = discovered_repo.clone().map(|repo| {
                    let slug = app.slug.clone();
                    Button::new("retry-rel")
                        .outline()
                        .small()
                        .icon(IconName::RefreshCw)
                        .label("Retry")
                        .on_click(move |_, _, cx| {
                            let s = slug.clone();
                            let r = repo.clone();
                            view.update(cx, |this, cx| {
                                this.fetch_release_notes_if_needed(&s, &r, cx);
                            });
                        })
                });
                card.child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(IconName::TriangleAlert)
                                        .small()
                                        .text_color(cx.theme().warning),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(err.clone()),
                                ),
                        )
                        .when_some(retry_btn, |this, btn| this.child(btn)),
                )
            } else if let Some(repo) = &discovered_repo {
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
        AppDetailTab::Sources => {
            let installed_entries = state.find_all_installed_for_app(app);
            let primary_inst = installed_entries.first().copied();
            let pkg_key = primary_inst
                .map(|i| i.effective_package_id().to_string())
                .or_else(|| app.sources.preferred(&state.settings.source_priority).map(|(_, id)| id.to_string()))
                .unwrap_or_else(|| app.slug.clone());
            let installed_ver = primary_inst
                .map(|i| i.installed_version.clone())
                .unwrap_or_default();
            let current_linked_repo = primary_inst
                .and_then(|i| state.custom_or_catalog_github_repo(i))
                .or_else(|| app.sources.github_repo.clone());
            let suggested_hint = primary_inst
                .and_then(|i| state.suggested_github_hint_for(i))
                .map(str::to_string);
            let status_note = state.github_repo_statuses.get(&pkg_key).cloned();
            let is_checking_gh = state.checking_github_repo.as_deref() == Some(pkg_key.as_str());
            let slug_for_save = app.slug.clone();
            let slug_for_unlink = app.slug.clone();
            let slug_for_chk = app.slug.clone();
            let slug_for_hint = app.slug.clone();
            let app_name_search = app.name.clone();
            let key_save = pkg_key.clone();
            let key_unlink = pkg_key.clone();
            let key_chk = pkg_key.clone();
            let key_hint = pkg_key.clone();
            let ver_save = installed_ver.clone();
            let ver_unlink = installed_ver.clone();
            let ver_chk = installed_ver.clone();
            let ver_hint = installed_ver;
            let repo_for_chk = current_linked_repo.clone();

            let v_save = view.clone();
            let v_unlink = view.clone();
            let v_chk = view.clone();
            let v_hint = view.clone();
            let v_find = view.clone();
            let v_enable_gh = view.clone();

            let dev_tool_entry = crate::state::dev_tool_source_and_id(app);
            let v_dev = view.clone();
            let app_busy = state.active_task_for_app(app).is_some();

            card.child(
                v_flex()
                    .gap_3()
                    .when_some(dev_tool_entry, |this, (dev_src, dev_id)| {
                        this.child(source_row(
                            app,
                            dev_src,
                            Some(dev_id),
                            &installed_entries,
                            app_busy,
                            v_dev,
                            cx,
                        ))
                    })
                    .child(source_row(
                        app,
                        PackageSourceKind::Winget,
                        app.sources.winget.as_deref(),
                        &installed_entries,
                        app_busy,
                        view.clone(),
                        cx,
                    ))
                    .child(source_row(
                        app,
                        PackageSourceKind::Scoop,
                        app.sources.scoop.as_deref(),
                        &installed_entries,
                        app_busy,
                        view.clone(),
                        cx,
                    ))
                    .child(source_row(
                        app,
                        PackageSourceKind::Chocolatey,
                        app.sources.choco.as_deref(),
                        &installed_entries,
                        app_busy,
                        view.clone(),
                        cx,
                    ))
                    .child(source_row(
                        app,
                        PackageSourceKind::GitHub,
                        current_linked_repo.as_deref(),
                        &installed_entries,
                        app_busy,
                        view,
                        cx,
                    ))
                    .child(
                        div()
                            .p_3()
                            .rounded(px(10.0))
                            .bg(cx.theme().secondary)
                            .border_1()
                            .border_color(cx.theme().border.opacity(0.8))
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
                                                v_flex()
                                                    .gap_0p5()
                                                    .child(
                                                        h_flex()
                                                            .gap_2()
                                                            .items_center()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_semibold()
                                                                    .text_color(cx.theme().foreground)
                                                                    .child("Track Updates via GitHub Releases"),
                                                            )
                                                            .child(badge_pill(
                                                                "HTTPS API • No git.exe needed",
                                                                cx.theme().accent,
                                                                cx.theme().accent.opacity(0.14),
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child("Link any GitHub repository (owner/repo or URL) to track & install releases for unmanaged or GitHub-hosted apps."),
                                                    ),
                                            ),
                                    )
                                    .when(!state.settings.enable_github_releases, |this| {
                                        this.child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .px_3()
                                                .py_2()
                                                .rounded(px(8.0))
                                                .bg(cx.theme().warning.opacity(0.14))
                                                .border_1()
                                                .border_color(cx.theme().warning.opacity(0.4))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().foreground)
                                                        .child("GitHub Releases source is currently disabled in Settings."),
                                                )
                                                .child(
                                                    Button::new("det-gh-enable")
                                                        .primary()
                                                        .xsmall()
                                                        .label("Enable GitHub Releases")
                                                        .on_click(move |_, _, cx| {
                                                            v_enable_gh.update(cx, |app, cx| {
                                                                app.set_package_source_enabled(
                                                                    PackageSourceKind::GitHub,
                                                                    true,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                ),
                                        )
                                    })
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(240.0))
                                                    .child(Input::new(&app_root.detail_github_repo_input).small()),
                                            )
                                            .child(
                                                Button::new("det-gh-save")
                                                    .primary()
                                                    .xsmall()
                                                    .icon(IconName::Check)
                                                    .label("Save Repo")
                                                    .on_click(move |_, window, cx| {
                                                        let k = key_save.clone();
                                                        let s = slug_for_save.clone();
                                                        let v = ver_save.clone();
                                                        v_save.update(cx, |app, cx| {
                                                            app.set_custom_github_repo_link(
                                                                &k,
                                                                &s,
                                                                &v,
                                                                None,
                                                                Some(window),
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                            .when_some(repo_for_chk, |this, repo| {
                                                this.child(
                                                    Button::new("det-gh-check")
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::RefreshCw)
                                                        .loading(is_checking_gh)
                                                        .label("Check Releases")
                                                        .on_click(move |_, _, cx| {
                                                            let k = key_chk.clone();
                                                            let s = slug_for_chk.clone();
                                                            let v = ver_chk.clone();
                                                            let r = repo.clone();
                                                            v_chk.update(cx, |app, cx| {
                                                                app.check_single_github_repo_update(
                                                                    &k, &r, &v, &s, cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                            })
                                            .child(
                                                Button::new("det-gh-find")
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::Search)
                                                    .label("Find on GitHub")
                                                    .on_click(move |_, window, cx| {
                                                        let q = app_name_search.clone();
                                                        v_find.update(cx, |app, cx| {
                                                            app.search_github_for_app_name(&q, window, cx);
                                                        });
                                                    }),
                                            )
                                            .when(
                                                state
                                                    .settings
                                                    .custom_github_repo_for(&pkg_key)
                                                    .is_some(),
                                                |this| {
                                                    this.child(
                                                        Button::new("det-gh-unlink")
                                                            .danger()
                                                            .outline()
                                                            .xsmall()
                                                            .icon(IconName::Trash)
                                                            .label("Unlink")
                                                            .on_click(move |_, window, cx| {
                                                                let k = key_unlink.clone();
                                                                let s = slug_for_unlink.clone();
                                                                let v = ver_unlink.clone();
                                                                v_unlink.update(cx, |app, cx| {
                                                                    app.set_custom_github_repo_link(
                                                                        &k,
                                                                        &s,
                                                                        &v,
                                                                        Some(""),
                                                                        Some(window),
                                                                        cx,
                                                                    );
                                                                });
                                                            }),
                                                    )
                                                },
                                            ),
                                    )
                                    .when_some(suggested_hint, |this, hint| {
                                        if current_linked_repo.is_none() {
                                            let hint_use = hint.clone();
                                            this.child(
                                                h_flex()
                                                    .gap_2()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(format!("Detected in Windows Registry metadata: {hint}")),
                                                    )
                                                    .child(
                                                        Button::new("det-gh-use-hint")
                                                            .outline()
                                                            .xsmall()
                                                            .icon(IconName::Link2)
                                                            .label(format!("Track {hint_use}"))
                                                            .on_click(move |_, window, cx| {
                                                                let k = key_hint.clone();
                                                                let s = slug_for_hint.clone();
                                                                let v = ver_hint.clone();
                                                                let h = hint_use.clone();
                                                                v_hint.update(cx, |app, cx| {
                                                                    app.set_custom_github_repo_link(
                                                                        &k,
                                                                        &s,
                                                                        &v,
                                                                        Some(&h),
                                                                        Some(window),
                                                                        cx,
                                                                    );
                                                                });
                                                            }),
                                                    ),
                                            )
                                        } else {
                                            this
                                        }
                                    })
                                    .when_some(status_note, |this, note| {
                                        this.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().primary)
                                                .child(format!("Status: {note}")),
                                        )
                                    }),
                            ),
                    ),
            )
        }
        AppDetailTab::Specs => {
            let inst_match = state.find_installed_for_app(app);
            let installed_ver = inst_match
                .map(|i| {
                    let clean = altair_core::normalize_display_version(&i.installed_version);
                    if clean.is_empty() {
                        "Installed (version unknown)".to_string()
                    } else {
                        format!("v{clean}")
                    }
                })
                .unwrap_or_else(|| "Not installed".to_string());
            let pending_ver = inst_match
                .and_then(|i| i.available_version.as_deref())
                .map(altair_core::normalize_display_version)
                .filter(|v| !v.is_empty())
                .map(|v| format!("v{v}"))
                .unwrap_or_else(|| "Up to date / None detected".to_string());
            let catalog_ver = {
                let clean = altair_core::normalize_display_version(&app.version);
                if clean.is_empty() {
                    "Live upstream".to_string()
                } else {
                    format!("v{clean}")
                }
            };
            card.child(
                v_flex()
                    .gap_2()
                    .child(spec_line("Canonical Slug", &app.slug, cx))
                    .child(spec_line("Installed Version", &installed_ver, cx))
                    .child(spec_line("Pending Update", &pending_ver, cx))
                    .child(spec_line("Catalog Version", &catalog_ver, cx))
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
                    "Install Mechanism",
                    &match crate::state::dev_tool_source_and_id(app)
                        .map(|(src, id)| (src, id.to_string()))
                        .or_else(|| state.resolve_install_source_for_app(app, false))
                    {
                        Some((PackageSourceKind::Winget, id)) => {
                            format!("winget install --id {id} --exact --silent")
                        }
                        Some((PackageSourceKind::MsStore, id)) => {
                            format!("winget install --id {id} --exact --source msstore --silent")
                        }
                        Some((PackageSourceKind::Scoop, id)) => {
                            format!("scoop install {id}")
                        }
                        Some((PackageSourceKind::Chocolatey, id)) => {
                            format!("choco install {id} -y")
                        }
                        Some((PackageSourceKind::GitHub, repo)) => {
                            format!("GitHub Release ({repo}) -> Auto MSI / EXE / Portable ZIP")
                        }
                        Some((PackageSourceKind::Npm, id)) => {
                            format!("npm install -g {id}")
                        }
                        Some((PackageSourceKind::Pipx, id)) => {
                            format!("pipx install {id}")
                        }
                        Some((PackageSourceKind::UvTool, id)) => {
                            format!("uv tool install {id}")
                        }
                        Some((PackageSourceKind::DotNet, id)) => {
                            format!("dotnet tool install --global {id}")
                        }
                        Some((PackageSourceKind::Cargo, id)) => {
                            format!("cargo install {id} --locked")
                        }
                        Some((PackageSourceKind::PowerShellGallery, id)) => {
                            format!("Install-PSResource -Name {id} -Scope CurrentUser")
                        }
                        Some((PackageSourceKind::Bun, id)) => {
                            format!("bun add -g {id}")
                        }
                        Some((PackageSourceKind::Pip, id)) => {
                            format!("pip install {id}")
                        }
                        Some((PackageSourceKind::Vcpkg, id)) => {
                            format!("vcpkg install {id}")
                        }
                        _ => format!(
                            "winget install --id {} --exact --silent",
                            app.sources.winget.as_deref().unwrap_or(&app.slug)
                        ),
                    },
                    cx,
                )),
        )
        },
    };
    tab_body.into_any_element()
}

fn source_row(
    app: &CatalogApp,
    kind: PackageSourceKind,
    id: Option<&str>,
    installed_entries: &[&InstalledApp],
    app_busy: bool,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let can_install = id.is_some() && kind != PackageSourceKind::Unknown;
    let installed_here = installed_entries.iter().find(|i| i.source == kind).copied();
    let other_installed: Vec<&str> = installed_entries
        .iter()
        .filter(|i| i.source != kind)
        .map(|i| i.source.display_name())
        .collect();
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
        .border_color(if installed_here.is_some() {
            cx.theme().success.opacity(0.45)
        } else {
            cx.theme().border.opacity(0.6)
        })
        .hover(move |s| s.border_color(primary.opacity(0.45)).shadow_sm())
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
                                .font_medium()
                                .text_color(cx.theme().foreground)
                                .child(kind.display_name()),
                        )
                        .when_some(installed_here, |this, inst| {
                            let clean =
                                altair_core::normalize_display_version(&inst.installed_version);
                            let ver_lbl = if clean.is_empty() {
                                "Installed".to_string()
                            } else {
                                format!("Installed v{clean}")
                            };
                            this.child(badge_pill(
                                &ver_lbl,
                                cx.theme().success,
                                cx.theme().success.opacity(0.16),
                            ))
                        }),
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
            let btn_label = if app_busy {
                "In Queue".to_string()
            } else if installed_here.is_some() {
                format!("Reinstall via {}", kind.display_name())
            } else if !other_installed.is_empty() {
                format!("Install Side-by-Side ({})", kind.display_name())
            } else {
                format!("Install via {}", kind.display_name())
            };
            let tip = if app_busy {
                "An operation is already queued or running for this app".to_string()
            } else if installed_here.is_some() {
                format!("Reinstall {} from this active source", kind.display_name())
            } else if !other_installed.is_empty() {
                format!(
                    "Currently installed via {}; clicking installs an additional copy via {}",
                    other_installed.join(", "),
                    kind.display_name()
                )
            } else {
                format!("Install {} using {}", app.name, kind.display_name())
            };
            this.child(
                Button::new(SharedString::from(format!("src-inst-{kind:?}")))
                    .outline()
                    .xsmall()
                    .disabled(app_busy)
                    .icon(IconName::Download)
                    .label(btn_label)
                    .tooltip(tip)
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
