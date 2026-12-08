use crate::app::AltairApp;
use crate::components::{
    active_task_pill, app_squircle_icon_with_cache, badge_pill, filter_chip, sticky_page,
};
use crate::state::{AppDetailTab, Screen};
use crate::toasts::ToastLevel;
use altair_core::{BadgeKind, Category, InstallScope, TargetArch};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 3: Detailed App View with Split Install options, Release Notes, Version Picker, and Gallery.
mod tabs;
use tabs::render_detail_tab_body;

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
    let preferred_pkg_id = app
        .sources
        .preferred(&state.settings.source_priority)
        .map(|(_, id)| id.to_string())
        .or_else(|| winget_id.clone());
    let saved_pkg_opts = preferred_pkg_id
        .as_deref()
        .and_then(|id| state.settings.package_options_for(id))
        .cloned();
    let has_custom_pkg_opts = saved_pkg_opts.is_some();
    let sha_info = state
        .release_sha256
        .get(&app.slug)
        .or_else(|| {
            preferred_pkg_id
                .as_deref()
                .and_then(|id| state.release_sha256.get(id))
        })
        .cloned();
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
                                        .when(has_custom_pkg_opts, |this| {
                                            this.child(badge_pill(
                                                "Custom Options",
                                                cx.theme().primary,
                                                cx.theme().primary.opacity(0.14),
                                            ))
                                        })
                                        .when_some(sha_info.clone(), |this, (digest, src)| {
                                            let short_hex: String = digest.chars().take(12).collect();
                                            let _ = src;
                                            this.child(badge_pill(
                                                &format!("SHA-256: {short_hex}…"),
                                                cx.theme().success,
                                                cx.theme().success.opacity(0.16),
                                            ))
                                        })
                                        .when(
                                            sha_info.is_none() && github_repo.is_some(),
                                            |this| {
                                                this.child(badge_pill(
                                                    "No Checksum Published",
                                                    cx.theme().muted_foreground,
                                                    cx.theme().secondary,
                                                ))
                                            },
                                        )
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
                                            .when_some(preferred_pkg_id.clone(), |this, pid| {
                                                let pid_sync = pid;
                                                this.child(
                                                    Button::new("detail-opts-toggle")
                                                        .ghost()
                                                        .xsmall()
                                                        .icon(IconName::Settings)
                                                        .label(if state.detail_options_open {
                                                            "Hide Options"
                                                        } else if has_custom_pkg_opts {
                                                            "Custom Options"
                                                        } else {
                                                            "Install Options"
                                                        })
                                                        .tooltip("Customize & remember per-package scope, arch, flags, and shortcut rules across updates")
                                                        .on_click(move |_, window, cx| {
                                                            let pid_inner = pid_sync.clone();
                                                            v_opts.update(cx, |this, cx| {
                                                                this.state.detail_options_open =
                                                                    !this.state.detail_options_open;
                                                                if this.state.detail_options_open {
                                                                    this.sync_detail_option_inputs(
                                                                        &pid_inner, window, cx,
                                                                    );
                                                                } else {
                                                                    cx.notify();
                                                                }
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
        // Per-App Persistent Install & Update Options
        .when(state.detail_options_open && preferred_pkg_id.is_some(), |this| {
            let pid = preferred_pkg_id.clone().unwrap_or_default();
            let cur_opts = saved_pkg_opts.clone().unwrap_or_default();
            let versions = winget_id
                .as_deref()
                .and_then(|id| state.available_versions.get(id))
                .cloned()
                .unwrap_or_default();
            let loading_vers = winget_id
                .as_deref()
                .is_some_and(|id| state.loading_versions.as_deref() == Some(id));
            let v_clear_ver = view.clone();
            let v_save = view.clone();
            let v_reset = view.clone();
            let pid_save = pid.clone();
            let pid_reset = pid.clone();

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
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(format!(
                                                "Install & Update Options for {pid} (remembered across updates)"
                                            )),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .when(loading_vers, |b| {
                                                b.child(badge_pill(
                                                    "Loading versions...",
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.14),
                                                ))
                                            })
                                            .child(
                                                Button::new("det-opts-reset")
                                                    .ghost()
                                                    .xsmall()
                                                    .label("Reset Defaults")
                                                    .on_click(move |_, window, cx| {
                                                        v_reset.update(cx, |this, cx| {
                                                            this.reset_detail_package_options(
                                                                &pid_reset, window, cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("det-opts-save")
                                                    .primary()
                                                    .xsmall()
                                                    .icon(IconName::Check)
                                                    .label("Save Overrides")
                                                    .on_click(move |_, window, cx| {
                                                        let pid_s = pid_save.clone();
                                                        v_save.update(cx, |this, cx| {
                                                            this.save_detail_package_options(
                                                                &pid_s,
                                                                |_| {},
                                                                Some(window),
                                                                cx,
                                                            );
                                                            this.push_toast(
                                                                None,
                                                                format!("Saved custom options for {pid_s}."),
                                                                Some(ToastLevel::Success),
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("Scope:"),
                                    )
                                    .children(
                                        [
                                            ("Global Default", None),
                                            ("User", Some(InstallScope::User)),
                                            ("Machine", Some(InstallScope::Machine)),
                                        ]
                                        .into_iter()
                                        .map(|(lbl, sc)| {
                                            let v = view.clone();
                                            let pid_sc = pid.clone();
                                            filter_chip(
                                                &format!("det-scope-{lbl}"),
                                                lbl,
                                                cur_opts.scope == sc,
                                                None,
                                                cx,
                                                move |_, cx| {
                                                    let p = pid_sc.clone();
                                                    v.update(cx, |this, cx| {
                                                        this.save_detail_package_options(
                                                            &p,
                                                            |o| o.scope = sc,
                                                            None,
                                                            cx,
                                                        );
                                                    });
                                                },
                                            )
                                        }),
                                    )
                                    .child(
                                        div()
                                            .ml_3()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("Arch:"),
                                    )
                                    .children(
                                        [
                                            ("Global Default", None),
                                            ("x64", Some(TargetArch::X64)),
                                            ("arm64", Some(TargetArch::Arm64)),
                                        ]
                                        .into_iter()
                                        .map(|(lbl, ar)| {
                                            let v = view.clone();
                                            let pid_ar = pid.clone();
                                            filter_chip(
                                                &format!("det-arch-{lbl}"),
                                                lbl,
                                                cur_opts.arch == ar,
                                                None,
                                                cx,
                                                move |_, cx| {
                                                    let p = pid_ar.clone();
                                                    v.update(cx, |this, cx| {
                                                        this.save_detail_package_options(
                                                            &p,
                                                            |o| o.arch = ar,
                                                            None,
                                                            cx,
                                                        );
                                                    });
                                                },
                                            )
                                        }),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .flex_wrap()
                                    .child({
                                        let v = view.clone();
                                        let p = pid.clone();
                                        filter_chip(
                                            "det-opt-nodesk",
                                            "Skip Desktop Shortcut",
                                            cur_opts.no_desktop_shortcut,
                                            None,
                                            cx,
                                            move |_, cx| {
                                                let id = p.clone();
                                                v.update(cx, |this, cx| {
                                                    this.save_detail_package_options(
                                                        &id,
                                                        |o| o.no_desktop_shortcut = !o.no_desktop_shortcut,
                                                        None,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    })
                                    .child({
                                        let v = view.clone();
                                        let p = pid.clone();
                                        filter_chip(
                                            "det-opt-nostart",
                                            "Skip Start Menu Shortcut",
                                            cur_opts.no_start_menu_shortcuts,
                                            None,
                                            cx,
                                            move |_, cx| {
                                                let id = p.clone();
                                                v.update(cx, |this, cx| {
                                                    this.save_detail_package_options(
                                                        &id,
                                                        |o| {
                                                            o.no_start_menu_shortcuts =
                                                                !o.no_start_menu_shortcuts
                                                        },
                                                        None,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    })
                                    .child({
                                        let v = view.clone();
                                        let p = pid.clone();
                                        filter_chip(
                                            "det-opt-skiphash",
                                            "Skip Hash Check",
                                            cur_opts.skip_hash_check,
                                            None,
                                            cx,
                                            move |_, cx| {
                                                let id = p.clone();
                                                v.update(cx, |this, cx| {
                                                    this.save_detail_package_options(
                                                        &id,
                                                        |o| o.skip_hash_check = !o.skip_hash_check,
                                                        None,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    })
                                    .child({
                                        let v = view.clone();
                                        let p = pid.clone();
                                        filter_chip(
                                            "det-opt-interactive",
                                            "Always Interactive",
                                            cur_opts.interactive,
                                            None,
                                            cx,
                                            move |_, cx| {
                                                let id = p.clone();
                                                v.update(cx, |this, cx| {
                                                    this.save_detail_package_options(
                                                        &id,
                                                        |o| o.interactive = !o.interactive,
                                                        None,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    }),
                            )
                            .when(installed.is_none() && !versions.is_empty(), |b| {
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
