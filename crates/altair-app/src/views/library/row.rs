use crate::app::AltairApp;
use crate::components::{
    active_task_pill, badge_pill, installed_app_icon_with_cache, selectable_hover_row,
};
use altair_core::{CardDensity, InstallScope, InstalledApp, PackageSourceKind, QueueTask};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

pub(super) struct LibraryRowProps<'a> {
    pub app: &'a InstalledApp,
    pub icon_path: Option<&'a Path>,
    pub selected: bool,
    pub active_task: Option<&'a QueueTask>,
    pub failed_task_id: Option<u64>,
    pub is_running: bool,
    pub unmanaged_tip: &'static str,
    pub linked_github_repo: Option<&'a str>,
    pub density: CardDensity,
    pub view: Entity<AltairApp>,
}

pub(super) fn render_library_row(props: LibraryRowProps<'_>, cx: &App) -> Stateful<Div> {
    let LibraryRowProps {
        app,
        icon_path,
        selected,
        active_task,
        failed_task_id,
        is_running,
        unmanaged_tip,
        linked_github_repo,
        density,
        view,
    } = props;
    let key = app.effective_package_id().to_string();
    let inst_for_title = app.clone();
    let inst_for_btn = app.clone();
    let v_sel = view.clone();
    let v_title = view.clone();
    let v_det = view.clone();
    let v_upd = view.clone();
    let v_admin = view.clone();
    let v_pin = view.clone();
    let v_unign = view.clone();
    let v_uninst = view.clone();
    let key_sel = key.clone();
    let key_upd = key.clone();
    let key_pin = key.clone();
    let key_unign = key.clone();
    let key_uninst = key.clone();
    let name_upd = app.name.clone();
    let name_launch = app.name.clone();
    let name_uninst = app.name.clone();
    let install_loc = app.install_location.clone();
    let install_loc_launch = app.install_location.clone();
    let v_launch = view.clone();
    let has_upd = app.has_pending_update();
    let src = app.source;

    let row_pad_y = match density {
        CardDensity::Compact => px(6.0),
        CardDensity::Comfortable => px(10.0),
        CardDensity::Spacious => px(14.0),
    };

    selectable_hover_row(SharedString::from(format!("lib-row-{key}")), selected, cx)
        .px_4()
        .py(row_pad_y)
        .rounded(px(10.0))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .gap_3()
                .child(
                    Button::new(SharedString::from(format!("lib-chk-{key}")))
                        .ghost()
                        .xsmall()
                        .icon(if selected {
                            IconName::Check
                        } else {
                            IconName::Square
                        })
                        .on_click(move |_, _, cx| {
                            let k = key_sel.clone();
                            v_sel.update(cx, |app, cx| {
                                if !app.state.selected_library_ids.remove(&k) {
                                    app.state.selected_library_ids.insert(k);
                                }
                                cx.notify();
                            });
                        }),
                )
                .child(installed_app_icon_with_cache(&app.name, icon_path, 34.0))
                .child(
                    v_flex()
                        .id(SharedString::from(format!("lib-info-{key}")))
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            let inst = inst_for_title.clone();
                            v_title.update(cx, |this, cx| {
                                this.open_installed_app_detail(&inst, cx);
                            });
                        })
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .truncate()
                                        .child(app.name.clone()),
                                )
                                .when_some(app.install_scope, |this, sc| {
                                    let label = match sc {
                                        InstallScope::Machine => "All Users",
                                        InstallScope::User => "Per-User",
                                    };
                                    this.child(badge_pill(
                                        label,
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    ))
                                })
                                .when(has_upd, |this| {
                                    let inst_v = altair_core::normalize_display_version(
                                        &app.installed_version,
                                    );
                                    let inst_disp = if inst_v.is_empty() { "?" } else { &inst_v };
                                    let avail_v = altair_core::normalize_display_version(
                                        app.available_version.as_deref().unwrap_or(""),
                                    );
                                    this.child(badge_pill(
                                        &format!("Update: v{inst_disp} → v{avail_v}"),
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.16),
                                    ))
                                })
                                .when(app.is_pinned, |this| {
                                    this.child(badge_pill(
                                        "Pinned",
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.16),
                                    ))
                                })
                                .when(app.is_ignored, |this| {
                                    this.child(badge_pill(
                                        "Ignored",
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.16),
                                    ))
                                })
                                .when(app.is_self_updating, |this| {
                                    this.child(badge_pill(
                                        "Self-Updating",
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    ))
                                })
                                .when(is_running, |this| {
                                    this.child(badge_pill(
                                        "Running",
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.16),
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child({
                                    let pub_str = if app.publisher.is_empty() {
                                        "Unknown publisher"
                                    } else {
                                        &app.publisher
                                    };
                                    let inst_v = altair_core::normalize_display_version(
                                        &app.installed_version,
                                    );
                                    let inst_disp = if inst_v.is_empty() { "—" } else { &inst_v };
                                    let id_str = app.effective_package_id();
                                    let eff_src = app.effective_update_source();
                                    let upd_via = if has_upd && eff_src != src {
                                        format!(" (via {})", eff_src.display_name())
                                    } else {
                                        String::new()
                                    };
                                    if has_upd {
                                        let avail_v = altair_core::normalize_display_version(
                                            app.available_version.as_deref().unwrap_or(""),
                                        );
                                        let avail_disp = if avail_v.is_empty() {
                                            "—"
                                        } else {
                                            &avail_v
                                        };
                                        format!(
                                            "{pub_str} • Installed: v{inst_disp} • Update: v{avail_disp}{upd_via} • {id_str}"
                                        )
                                    } else if inst_v.is_empty() {
                                        format!("{pub_str} • Installed: — • {id_str}")
                                    } else {
                                        format!("{pub_str} • Installed: v{inst_v} • {id_str}")
                                    }
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(
                        if app.is_altair_app() && app.source == PackageSourceKind::GitHub {
                            let tip = SharedString::from(
                                "Altair App Store — managed via built-in GitHub Releases self-updater",
                            );
                            h_flex()
                                .id(SharedString::from(format!("lib-gh-tip-{key}")))
                                .child(badge_pill(
                                    app.source.display_name(),
                                    cx.theme().primary,
                                    cx.theme().secondary,
                                ))
                                .tooltip(move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                                        .build(window, cx)
                                })
                                .into_any_element()
                        } else if let Some(repo) = linked_github_repo
                            && (app.source == PackageSourceKind::Unknown
                                || app.effective_update_source() == PackageSourceKind::GitHub)
                        {
                            let owner_label = if app.source == PackageSourceKind::Unknown {
                                "GitHub".to_string()
                            } else {
                                format!("{} → GitHub", app.source.display_name())
                            };
                            let repo_tip = SharedString::from(format!(
                                "Tracked via GitHub Releases ({repo}) — HTTPS API"
                            ));
                            h_flex()
                                .id(SharedString::from(format!("lib-gh-tip-{key}")))
                                .child(badge_pill(
                                    &owner_label,
                                    cx.theme().accent,
                                    cx.theme().secondary,
                                ))
                                .tooltip(move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(repo_tip.clone())
                                        .build(window, cx)
                                })
                                .into_any_element()
                        } else if app.source == PackageSourceKind::Unknown {
                            let v_track = view.clone();
                            let inst_track = app.clone();
                            h_flex()
                                .id(SharedString::from(format!("lib-unm-tip-{key}")))
                                .gap_1()
                                .items_center()
                                .child(badge_pill(
                                    app.source.display_name(),
                                    cx.theme().warning,
                                    cx.theme().secondary,
                                ))
                                .child(
                                    Button::new(SharedString::from(format!("lib-track-gh-{key}")))
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::Github)
                                        .tooltip("Link a GitHub repository to check updates for this unmanaged app")
                                        .on_click(move |_, window, cx| {
                                            let inst = inst_track.clone();
                                            v_track.update(cx, |this, cx| {
                                                let slug = this.state.register_installed_detail_app(&inst);
                                                let hint = this
                                                    .state
                                                    .suggested_github_hint_for(&inst)
                                                    .map(str::to_string);
                                                let pkg = inst.effective_package_id().to_string();
                                                this.state.detail_tab = crate::state::AppDetailTab::Sources;
                                                this.sync_detail_github_input(
                                                    &pkg,
                                                    hint.as_deref(),
                                                    window,
                                                    cx,
                                                );
                                                this.open_app_detail(&slug, cx);
                                            });
                                        }),
                                )
                                .tooltip({
                                    let why = SharedString::from(unmanaged_tip);
                                    move |window, cx| {
                                        gpui_kit::component::tooltip::Tooltip::new(why.clone())
                                            .build(window, cx)
                                    }
                                })
                                .into_any_element()
                        } else {
                            badge_pill(
                                app.source.display_name(),
                                cx.theme().primary,
                                cx.theme().secondary,
                            )
                            .into_any_element()
                        },
                    )
                        .when_some(active_task, |this, task| {
                            this.child(active_task_pill(task, cx))
                        })
                        .when(active_task.is_none() && has_upd, |this| {
                            let id = key_upd.clone();
                            let nm = name_upd.clone();
                            let inst_v =
                                altair_core::normalize_display_version(&app.installed_version);
                            let inst_disp = if inst_v.is_empty() { "?" } else { &inst_v };
                            let avail_v = altair_core::normalize_display_version(
                                app.available_version.as_deref().unwrap_or(""),
                            );
                            let eff_upd_src = app.effective_update_source();
                            this.child(
                                Button::new(SharedString::from(format!("lib-upd-{key}")))
                                    .primary()
                                    .xsmall()
                                    .icon(IconName::ArrowUp)
                                    .label(format!("Update v{avail_v}"))
                                    .tooltip(format!(
                                        "Update from v{inst_disp} to v{avail_v} via {}",
                                        eff_upd_src.display_name()
                                    ))
                                    .on_click(move |_, window, cx| {
                                        v_upd.update(cx, |this, cx| {
                                            this.enqueue_upgrade_raw(&nm, &id, eff_upd_src, window, cx)
                                        });
                                    }),
                            )
                        })
                        .when_some(
                            failed_task_id.filter(|_| active_task.is_none()),
                            |this, ftid| {
                                this.child(
                                    Button::new(SharedString::from(format!("lib-admin-{key}")))
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::ShieldCheck)
                                        .label("Retry Admin")
                                        .on_click(move |_, window, cx| {
                                            v_admin.update(cx, |app, cx| {
                                                app.retry_task_as_admin(ftid, window, cx);
                                            });
                                        }),
                                )
                            },
                        )
                        .when_some(install_loc, |this, loc| {
                            this.child(
                                Button::new(SharedString::from(format!("lib-dir-{key}")))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::FolderOpen)
                                    .tooltip("Open install location in File Explorer")
                                    .on_click(move |_, _, cx| {
                                        cx.open_with_system(Path::new(&loc));
                                    }),
                            )
                        })
                        .child(
                            Button::new(SharedString::from(format!("lib-launch-{key}")))
                                .ghost()
                                .xsmall()
                                .icon(IconName::ExternalLink)
                                .label("Launch")
                                .tooltip("Launch installed app executable or Start Menu shortcut")
                                .on_click(move |_, window, cx| {
                                    let loc = install_loc_launch.clone();
                                    let nm = name_launch.clone();
                                    v_launch.update(cx, |this, cx| {
                                        this.launch_app_from_library(loc, nm, window, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("lib-open-{key}")))
                                .ghost()
                                .xsmall()
                                .label("Details")
                                .tooltip("Open full App Detail page")
                                .on_click(move |_, _, cx| {
                                    let inst = inst_for_btn.clone();
                                    v_det.update(cx, |this, cx| {
                                        this.open_installed_app_detail(&inst, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("lib-pin-{key}")))
                                .ghost()
                                .xsmall()
                                .label(if app.is_pinned { "Unpin" } else { "Pin" })
                                .tooltip(if app.is_pinned {
                                    "Unpin version so future updates appear"
                                } else {
                                    "Pin current version to prevent updates"
                                })
                                .on_click(move |_, _, cx| {
                                    let k = key_pin.clone();
                                    v_pin.update(cx, |this, cx| this.toggle_pin(&k, cx));
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("lib-ign-{key}")))
                                .when(app.is_ignored, |b| b.outline().icon(IconName::RotateCcw))
                                .when(!app.is_ignored, |b| b.ghost())
                                .xsmall()
                                .label(if app.is_ignored { "Unignore" } else { "Ignore" })
                                .tooltip(if app.is_ignored {
                                    "Restore update notifications and Updates list visibility"
                                } else {
                                    "Hide future update notifications for this app"
                                })
                                .on_click(move |_, _, cx| {
                                    let id = key_unign.clone();
                                    v_unign
                                        .update(cx, |this, cx| this.toggle_ignore_package(&id, cx));
                                }),
                        )
                        .when(
                            active_task.is_none()
                                && (src != PackageSourceKind::Unknown
                                    || app.uninstall_command.is_some()),
                            |this| {
                                this.child(
                                    Button::new(SharedString::from(format!("lib-uninst-{key}")))
                                        .danger()
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Trash)
                                        .tooltip("Uninstall package cleanly")
                                        .on_click(move |_, window, cx| {
                                            let id = key_uninst.clone();
                                            let nm = name_uninst.clone();
                                            v_uninst.update(cx, |this, cx| {
                                                this.enqueue_uninstall(&nm, &id, src, window, cx)
                                            });
                                        }),
                                )
                            },
                        ),
                ),
        )
        .when_some(active_task, |this, task| {
            this.child(
                div().pt_2().child(
                    Progress::new(SharedString::from(format!("lib-prog-{key}")))
                        .loading(task.progress <= 0.5)
                        .value(task.progress),
                ),
            )
        })
}
