use crate::app::AltairApp;
use crate::components::{
    active_task_pill, app_squircle_icon_with_cache, badge_pill, filter_chip, loading_banner,
    sticky_page,
};
use crate::state::{AltairState, AppDetailTab, MediaSource, Screen};
use crate::toasts::ToastLevel;
use altair_core::{BadgeKind, CatalogApp, Category, PackageSourceKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 3: Detailed App View with Split Install options, Release Notes, Version Picker, and Gallery.
pub fn render_app_detail(
    app_root: &AltairApp,
    slug: &str,
    view: Entity<AltairApp>,
    cx: &App,
) -> impl IntoElement {
    let state = &app_root.state;
    let Some(app) = state.resolve_catalog_app(slug) else {
        return div()
            .p_8()
            .child("Application not found in catalog.")
            .into_any_element();
    };

    let installed = state.find_installed_for_app(&app);
    let installed_key = installed.map(|i| i.winget_id.clone().unwrap_or_else(|| i.id.clone()));
    let skipped_versions = installed_key
        .as_deref()
        .map(|k| state.skipped_versions_for_key(k))
        .unwrap_or_default();
    let active_task = state.active_task_for_app(&app);
    let failed_task_id = state
        .latest_failed_task_for_app(&app)
        .filter(|_| active_task.is_none() && !altair_pm::is_running_elevated())
        .map(|t| t.id);
    let v_admin = view.clone();
    let primary_cat = app
        .categories
        .first()
        .and_then(|s| Category::from_slug(s))
        .map(|c| c.display_name())
        .unwrap_or("Software");

    let v_back = view.clone();
    let v_install = view.clone();
    let v_portable = view.clone();
    let v_interactive = view.clone();
    let v_uninstall = view.clone();
    let v_tabs = view.clone();
    let app_slug = app.slug.clone();
    let app_slug2 = app.slug.clone();
    let app_slug3 = app.slug.clone();
    let app_slug4 = app.slug.clone();
    let winget_id = app.sources.winget.clone();
    let homepage = app.homepage.clone();
    let github_repo = app.sources.github_repo.clone();

    let header = h_flex()
        .justify_between()
        .items_center()
        .child(
            Button::new("detail-back")
                .ghost()
                .small()
                .icon(IconName::ArrowLeft)
                .label(format!("Back ({primary_cat})"))
                .tooltip("Return to previous screen (Esc)")
                .on_click(move |_, _, cx| {
                    v_back.update(cx, |this, cx| this.go_back(cx));
                }),
        )
        .child(
            h_flex()
                .gap_2()
                .when_some(winget_id.clone(), |this, wg| {
                    let v_copy = view.clone();
                    this.child(
                        Button::new("detail-copy-wg")
                            .outline()
                            .small()
                            .icon(IconName::Copy)
                            .label(format!("Copy {wg}"))
                            .tooltip("Copy WinGet package ID to clipboard")
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(wg.clone()));
                                let wg_copy = wg.clone();
                                v_copy.update(cx, |app, cx| {
                                    app.push_toast(
                                        None,
                                        format!("Copied {wg_copy} to clipboard"),
                                        Some(ToastLevel::Success),
                                        cx,
                                    );
                                });
                            }),
                    )
                })
                .when(!homepage.is_empty(), |this| {
                    let url = homepage.clone();
                    this.child(
                        Button::new("detail-homepage")
                            .outline()
                            .small()
                            .icon(IconName::ExternalLink)
                            .label("Homepage")
                            .tooltip("Open official publisher website in browser")
                            .on_click(move |_, _, cx| {
                                cx.open_url(&url);
                            }),
                    )
                }),
        );

    let body = v_flex()
        .gap_5()
        .w_full()
        // Hero Header Card
        .child(
            div()
                .p_6()
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .gap_5()
                        .items_start()
                        .flex_wrap()
                        .child(app_squircle_icon_with_cache(
                            &app,
                            state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                            80.0,
                        ))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(260.0))
                                .gap_2()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_2xl()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(app.name.clone()),
                                        )
                                        .when(app.has_badge(BadgeKind::Verified), |this| {
                                            this.child(badge_pill(
                                                "Verified",
                                                cx.theme().primary,
                                                cx.theme().primary.opacity(0.16),
                                            ))
                                        })
                                        .when(installed.is_some_and(|i| i.is_pinned), |this| {
                                            this.child(badge_pill(
                                                "Pinned",
                                                cx.theme().accent,
                                                cx.theme().accent.opacity(0.16),
                                            ))
                                        })
                                        .when(installed.is_some_and(|i| i.is_ignored), |this| {
                                            this.child(badge_pill(
                                                "Ignored Updates",
                                                cx.theme().warning,
                                                cx.theme().warning.opacity(0.16),
                                            ))
                                        })
                                        .children(skipped_versions.iter().map(|ver| {
                                            badge_pill(
                                                &format!("Skipped v{ver}"),
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            )
                                        })),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("by {}", app.publisher)),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .flex_wrap()
                                        .when(!app.license.is_empty(), |this| {
                                            this.child(badge_pill(
                                                &app.license,
                                                cx.theme().foreground,
                                                cx.theme().secondary,
                                            ))
                                        })
                                        .when(!app.version.is_empty(), |this| {
                                            this.child(badge_pill(
                                                &format!("v{}", app.version),
                                                cx.theme().accent,
                                                cx.theme().accent.opacity(0.15),
                                            ))
                                        })
                                        .when_some(app.size_mb, |this, mb| {
                                            this.child(badge_pill(
                                                &format!("{mb:.1} MB"),
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            ))
                                        })
                                        .when(app.has_badge(BadgeKind::Foss), |this| {
                                            this.child(badge_pill(
                                                "Open Source",
                                                cx.theme().success,
                                                cx.theme().success.opacity(0.15),
                                            ))
                                        })
                                        .when_some(installed, |this, inst| {
                                            let tech = inst.installer_tech();
                                            let needs_adm = inst.likely_requires_admin();
                                            this.child(badge_pill(
                                                tech.display_label(),
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            ))
                                            .child(badge_pill(
                                                if needs_adm {
                                                    "Admin UAC"
                                                } else {
                                                    "No Admin Required"
                                                },
                                                if needs_adm {
                                                    cx.theme().warning
                                                } else {
                                                    cx.theme().success
                                                },
                                                if needs_adm {
                                                    cx.theme().warning.opacity(0.15)
                                                } else {
                                                    cx.theme().success.opacity(0.15)
                                                },
                                            ))
                                        }),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_2()
                                .items_end()
                                .child(h_flex().gap_2().child(if let Some(task) = active_task {
                                    let v_q = view.clone();
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(active_task_pill(task, cx))
                                        .child(
                                            Button::new("detail-view-q")
                                                .outline()
                                                .small()
                                                .label("View Queue")
                                                .on_click(move |_, _, cx| {
                                                    v_q.update(cx, |this, cx| {
                                                        this.navigate(Screen::Queue, cx)
                                                    });
                                                }),
                                        )
                                        .into_any_element()
                                } else if let Some(inst) = installed {
                                    let has_upd = inst.has_pending_update();
                                    let id_for_uninst =
                                        inst.winget_id.clone().unwrap_or_else(|| inst.id.clone());
                                    let name_for_uninst = inst.name.clone();
                                    let name_for_launch = inst.name.clone();
                                    let loc_for_launch = inst.install_location.clone();
                                    let src_for_uninst = inst.source;
                                    let v_launch = v_uninstall.clone();
                                    h_flex()
                                        .gap_2()
                                        .when(has_upd, |this| {
                                            let s = app_slug.clone();
                                            let v = v_install.clone();
                                            this.child(
                                                Button::new("detail-update")
                                                    .primary()
                                                    .icon(IconName::ArrowUp)
                                                    .label(format!(
                                                        "Update ({})",
                                                        inst.available_version
                                                            .as_deref()
                                                            .unwrap_or("New")
                                                    ))
                                                    .on_click(move |_, window, cx| {
                                                        let slug = s.clone();
                                                        v.update(cx, |this, cx| {
                                                            this.enqueue_upgrade_by_slug(
                                                                &slug, window, cx,
                                                            )
                                                        });
                                                    }),
                                            )
                                        })
                                        .child(
                                            Button::new("detail-launch")
                                                .outline()
                                                .icon(IconName::ExternalLink)
                                                .label("Launch")
                                                .tooltip("Launch installed application")
                                                .on_click(move |_, window, cx| {
                                                    let loc = loc_for_launch.clone();
                                                    let nm = name_for_launch.clone();
                                                    v_launch.update(cx, |this, cx| {
                                                        this.launch_app_from_library(
                                                            loc, nm, window, cx,
                                                        )
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("detail-uninstall")
                                                .danger()
                                                .outline()
                                                .icon(IconName::Trash)
                                                .label("Uninstall")
                                                .tooltip("Uninstall package and optionally scan leftovers")
                                                .on_click(move |_, window, cx| {
                                                    let id = id_for_uninst.clone();
                                                    let nm = name_for_uninst.clone();
                                                    v_uninstall.update(cx, |this, cx| {
                                                        this.enqueue_uninstall(
                                                            &nm,
                                                            &id,
                                                            src_for_uninst,
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        )
                                        .into_any_element()
                                } else {
                                    Button::new("detail-install")
                                        .primary()
                                        .icon(IconName::Download)
                                        .label(
                                            state
                                                .selected_install_version
                                                .as_deref()
                                                .map(|v| format!("Install v{v}"))
                                                .unwrap_or_else(|| "Install Silent".to_string()),
                                        )
                                        .tooltip("Queue silent unattended installation")
                                        .on_click(move |_, window, cx| {
                                            let slug = app_slug.clone();
                                            v_install.update(cx, |this, cx| {
                                                this.enqueue_install_from_detail(
                                                    &slug, false, false, window, cx,
                                                )
                                            });
                                        })
                                        .into_any_element()
                                }))
                                .when(active_task.is_none(), |this| {
                                    let v_opts = view.clone();
                                    let v_adm = v_admin.clone();
                                    this.child(
                                        h_flex()
                                            .gap_2()
                                            .flex_wrap()
                                            .when_some(installed.zip(installed_key.clone()), |this, (inst, pkg_key)| {
                                                let v_pin = view.clone();
                                                let v_ign = view.clone();
                                                let key_pin = pkg_key.clone();
                                                let key_ign = pkg_key.clone();
                                                let is_pinned = inst.is_pinned;
                                                let is_ignored = inst.is_ignored;
                                                let skipped_pairs: Vec<(String, String)> =
                                                    skipped_versions
                                                        .iter()
                                                        .cloned()
                                                        .map(|ver| (pkg_key.clone(), ver))
                                                        .collect();
                                                this.child(
                                                    Button::new("detail-pin-toggle")
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::Bookmark)
                                                        .label(if is_pinned { "Unpin" } else { "Pin Version" })
                                                        .tooltip(if is_pinned {
                                                            "Allow future updates for this app"
                                                        } else {
                                                            "Pin installed version so automatic updates are skipped"
                                                        })
                                                        .on_click(move |_, _, cx| {
                                                            let k = key_pin.clone();
                                                            v_pin.update(cx, |this, cx| {
                                                                this.toggle_pin(&k, cx)
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    Button::new("detail-ignore-toggle")
                                                        .outline()
                                                        .xsmall()
                                                        .icon(if is_ignored {
                                                            IconName::RotateCcw
                                                        } else {
                                                            IconName::EyeOff
                                                        })
                                                        .label(if is_ignored {
                                                            "Unignore Updates"
                                                        } else {
                                                            "Ignore Updates"
                                                        })
                                                        .tooltip(if is_ignored {
                                                            "Restore update notifications and Updates visibility"
                                                        } else {
                                                            "Hide future updates for this package"
                                                        })
                                                        .on_click(move |_, _, cx| {
                                                            let k = key_ign.clone();
                                                            v_ign.update(cx, |this, cx| {
                                                                this.toggle_ignore_package(&k, cx)
                                                            });
                                                        }),
                                                )
                                                .children(skipped_pairs.into_iter().enumerate().map(
                                                    |(idx, (pk, ver))| {
                                                        let v_unskip = view.clone();
                                                        let ver_lbl = ver.clone();
                                                        Button::new(SharedString::from(format!(
                                                            "detail-unskip-{idx}"
                                                        )))
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::RotateCcw)
                                                        .label(format!("Clear Skip v{ver_lbl}"))
                                                        .tooltip("Restore this skipped version to the Updates list")
                                                        .on_click(move |_, _, cx| {
                                                            let p = pk.clone();
                                                            let v = ver.clone();
                                                            v_unskip.update(cx, |this, cx| {
                                                                this.unskip_version(&p, &v, cx);
                                                            });
                                                        })
                                                    },
                                                ))
                                            })
                                            .when_some(failed_task_id, |this, ftid| {
                                                this.child(
                                                    Button::new("detail-retry-admin")
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::ShieldCheck)
                                                        .label("Retry Last Failed as Admin")
                                                        .on_click(move |_, window, cx| {
                                                            v_adm.update(cx, |app, cx| {
                                                                app.retry_task_as_admin(
                                                                    ftid, window, cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                            })
                                            .when(app.sources.scoop.is_some(), |this| {
                                                this.child(
                                                    Button::new("detail-scoop")
                                                        .outline()
                                                        .xsmall()
                                                        .label("Install Portable (Scoop)")
                                                        .on_click(move |_, window, cx| {
                                                            let slug = app_slug2.clone();
                                                            v_portable.update(cx, |this, cx| {
                                                                this.enqueue_install_from_detail(
                                                                    &slug, true, false, window, cx,
                                                                )
                                                            });
                                                        }),
                                                )
                                            })
                                            .when(installed.is_none(), |this| {
                                                this.child(
                                                    Button::new("detail-interactive")
                                                        .outline()
                                                        .xsmall()
                                                        .label("Interactive Wizard")
                                                        .on_click(move |_, window, cx| {
                                                            let slug = app_slug3.clone();
                                                            v_interactive.update(cx, |this, cx| {
                                                                this.enqueue_install_from_detail(
                                                                    &slug, false, true, window, cx,
                                                                )
                                                            });
                                                        }),
                                                )
                                            })
                                            .when(installed.is_none(), |this| {
                                                this.child(
                                                    Button::new("detail-opts-toggle")
                                                        .ghost()
                                                        .xsmall()
                                                        .label(if state.detail_options_open {
                                                            "Hide Options"
                                                        } else {
                                                            "Version & Flags"
                                                        })
                                                        .on_click(move |_, _, cx| {
                                                            v_opts.update(cx, |this, cx| {
                                                                this.state.detail_options_open =
                                                                    !this.state.detail_options_open;
                                                                cx.notify();
                                                            });
                                                        }),
                                                )
                                            }),
                                    )
                                })
                                .when_some(active_task, |this, task| {
                                    this.child(
                                        v_flex().w(px(230.0)).gap_1().child(
                                            Progress::new("detail-prog")
                                                .loading(task.progress <= 0.5)
                                                .value(task.progress),
                                        ),
                                    )
                                }),
                        ),
                ),
        )
        // Info Tabs
        .when(state.detail_options_open && installed.is_none(), |this| {
            let versions = winget_id
                .as_deref()
                .and_then(|id| state.available_versions.get(id))
                .cloned()
                .unwrap_or_default();
            let loading_vers = winget_id
                .as_deref()
                .is_some_and(|id| state.loading_versions.as_deref() == Some(id));
            let v_clear_ver = view.clone();

            this.child(
                div()
                    .p_4()
                    .rounded(px(12.0))
                    .bg(cx.theme().secondary)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        v_flex()
                            .gap_3()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child("Advanced Install Options (Version Picker, --location & --override)"),
                                    )
                                    .when(loading_vers, |b| {
                                        b.child(badge_pill(
                                            "Loading versions...",
                                            cx.theme().accent,
                                            cx.theme().accent.opacity(0.14),
                                        ))
                                    }),
                            )
                            .when(!versions.is_empty(), |b| {
                                b.child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .items_center()
                                        .child(filter_chip(
                                            "ver-latest",
                                            "Latest",
                                            state.selected_install_version.is_none(),
                                            None,
                                            cx,
                                            move |_, cx| {
                                                v_clear_ver.update(cx, |this, cx| {
                                                    this.state.selected_install_version = None;
                                                    cx.notify();
                                                });
                                            },
                                        ))
                                        .children(versions.into_iter().take(10).map(|ver| {
                                            let v_pick = view.clone();
                                            let ver_click = ver.clone();
                                            let active = state
                                                .selected_install_version
                                                .as_deref()
                                                == Some(ver.as_str());
                                            filter_chip(
                                                &format!("ver-{ver}"),
                                                &ver,
                                                active,
                                                None,
                                                cx,
                                                move |_, cx| {
                                                    let picked = ver_click.clone();
                                                    v_pick.update(cx, |this, cx| {
                                                        this.state.selected_install_version =
                                                            Some(picked);
                                                        cx.notify();
                                                    });
                                                },
                                            )
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(2)
                                    .gap_3()
                                    .child(Input::new(&app_root.detail_location_input).cleanable(true))
                                    .child(Input::new(&app_root.detail_override_input).cleanable(true)),
                            ),
                    ),
            )
        })
        .child(
            TabBar::new("detail-tabs")
                .selected_index(match state.detail_tab {
                    AppDetailTab::Overview => 0,
                    AppDetailTab::WhatsNew => 1,
                    AppDetailTab::Sources => 2,
                    AppDetailTab::Specs => 3,
                })
                .on_click(move |idx, _, cx| {
                    let slug = app_slug4.clone();
                    let repo = github_repo.clone();
                    v_tabs.update(cx, |this, cx| {
                        this.state.detail_tab = match *idx {
                            0 => AppDetailTab::Overview,
                            1 => {
                                if let Some(r) = &repo {
                                    this.fetch_release_notes_if_needed(&slug, r, cx);
                                }
                                AppDetailTab::WhatsNew
                            }
                            2 => AppDetailTab::Sources,
                            _ => AppDetailTab::Specs,
                        };
                        cx.notify();
                    });
                })
                .child(Tab::new().label("Overview"))
                .child(Tab::new().label("What's New"))
                .child(Tab::new().label("Package Sources"))
                .child(Tab::new().label("Technical Specs")),
        )
        .child(render_detail_tab_body(state, &app, view, cx));

    sticky_page(header, body, cx).into_any_element()
}

fn render_detail_tab_body(
    state: &AltairState,
    app: &CatalogApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let card = div()
        .p_5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border);

    match state.detail_tab {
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
    }
}

fn source_row(
    app: &CatalogApp,
    kind: PackageSourceKind,
    id: Option<&str>,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let can_install = id.is_some()
        && matches!(
            kind,
            PackageSourceKind::Winget | PackageSourceKind::Scoop | PackageSourceKind::Chocolatey
        );
    let pkg_id = id.map(str::to_string);
    let app_clone = app.clone();

    h_flex()
        .justify_between()
        .items_center()
        .p_3()
        .rounded(px(8.0))
        .bg(cx.theme().secondary)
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
