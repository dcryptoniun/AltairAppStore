use crate::app::AltairApp;
use crate::components::{active_task_pill, app_squircle_icon_with_cache, badge_pill, sticky_page};
use crate::state::{AppDetailTab, Screen};
use crate::toasts::ToastLevel;
use altair_core::{BadgeKind, PackageSourceKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 3: Detailed App View with Split Install options, Release Notes, Version Picker, and Gallery.
mod options;
mod tabs;
use options::render_detail_options_panel;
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
    let installed_key = installed.map(|i| i.effective_package_id().to_string());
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
        .map(|s| state.localized_category_name(s))
        .unwrap_or_else(|| "Software".to_string());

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
    let (active_source, preferred_pkg_id) = if let Some(inst) = installed {
        (
            Some(inst.source),
            Some(inst.effective_package_id().to_string()),
        )
    } else {
        match state.resolve_install_source_for_app(&app, false) {
            Some((src, id)) => (Some(src), Some(id)),
            None => (None, winget_id.clone()),
        }
    };
    let saved_pkg_opts = preferred_pkg_id
        .as_deref()
        .and_then(|id| state.saved_options_for_app(&app, id));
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
    let github_repo = state.effective_github_repo_for(&app);

    let header = h_flex()
        .justify_between()
        .items_center()
        .child(
            Button::new("detail-back")
                .outline()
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
                                if let Some(safe) = crate::media::validate_external_open_url(&url) {
                                    cx.open_url(&safe);
                                }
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
                                                "Version Pinned",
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
                                        .children({
                                            let inst_ver = installed
                                                .map(|i| {
                                                    altair_core::normalize_display_version(
                                                        &i.installed_version,
                                                    )
                                                })
                                                .filter(|v| !v.is_empty());
                                            let pend_ver = installed
                                                .and_then(|i| i.available_version.as_deref())
                                                .map(altair_core::normalize_display_version)
                                                .filter(|v| !v.is_empty());
                                            let rel_ver = state
                                                .release_notes
                                                .get(&app.slug)
                                                .map(|r| {
                                                    altair_core::normalize_display_version(
                                                        &r.tag_name,
                                                    )
                                                })
                                                .filter(|v| !v.is_empty());
                                            let wg_ver = app
                                                .sources
                                                .winget
                                                .as_deref()
                                                .and_then(|id| state.available_versions.get(id))
                                                .and_then(|vs| vs.first())
                                                .map(|v| altair_core::normalize_display_version(v))
                                                .filter(|v| !v.is_empty());
                                            let cat_ver = {
                                                let cv = altair_core::normalize_display_version(
                                                    &app.version,
                                                );
                                                (!cv.is_empty()).then_some(cv)
                                            };
                                            let mut latest_ver: Option<String> = None;
                                            for cand in [cat_ver, rel_ver, wg_ver]
                                                .into_iter()
                                                .flatten()
                                            {
                                                latest_ver = Some(match latest_ver {
                                                    None => cand,
                                                    Some(cur) => {
                                                        altair_core::prefer_higher_version(
                                                            &cur, &cand,
                                                        )
                                                        .to_string()
                                                    }
                                                });
                                            }
                                            let mut pills: Vec<Div> = Vec::new();
                                            if let Some(iv) = inst_ver.as_ref() {
                                                pills.push(badge_pill(
                                                    &format!("Installed v{iv}"),
                                                    cx.theme().success,
                                                    cx.theme().success.opacity(0.16),
                                                ));
                                            } else if installed.is_some() {
                                                pills.push(badge_pill(
                                                    "Installed",
                                                    cx.theme().success,
                                                    cx.theme().success.opacity(0.16),
                                                ));
                                            }
                                            if let Some(uv) = pend_ver.as_ref() {
                                                pills.push(badge_pill(
                                                    &format!("Update v{uv}"),
                                                    cx.theme().primary,
                                                    cx.theme().primary.opacity(0.16),
                                                ));
                                            } else if let Some(lv) = latest_ver {
                                                let show_latest = match inst_ver.as_deref() {
                                                    Some(iv) => {
                                                        altair_core::compare_versions_clean(iv, &lv)
                                                            == altair_core::VersionComparison::Newer
                                                    }
                                                    None => true,
                                                };
                                                if show_latest {
                                                    pills.push(badge_pill(
                                                        &if installed.is_some() {
                                                            format!("Latest v{lv}")
                                                        } else {
                                                            format!("v{lv}")
                                                        },
                                                        cx.theme().accent,
                                                        cx.theme().accent.opacity(0.15),
                                                    ));
                                                }
                                            }
                                            pills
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
                                            let eff_upd = inst.effective_update_source();
                                            let dual_upd = inst.has_pending_update()
                                                && eff_upd != inst.source;
                                            this.child(badge_pill(
                                                tech.display_label(),
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            ))
                                            .when(dual_upd, |row| {
                                                row.child(badge_pill(
                                                    &format!(
                                                        "{} → Update via {}",
                                                        inst.source.display_name(),
                                                        eff_upd.display_name()
                                                    ),
                                                    cx.theme().primary,
                                                    cx.theme().primary.opacity(0.16),
                                                ))
                                            })
                                            .when(
                                                inst.has_pending_update()
                                                    && inst.is_self_updating
                                                    && state.settings.auto_ignore_self_updaters,
                                                |row| {
                                                    row.child(badge_pill(
                                                        "Hidden in Updates (Self-Updating)",
                                                        cx.theme().warning,
                                                        cx.theme().warning.opacity(0.15),
                                                    ))
                                                },
                                            )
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
                                    let id_for_uninst = inst.effective_package_id().to_string();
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
                                            let avail_clean = inst
                                                .available_version
                                                .as_deref()
                                                .map(altair_core::normalize_display_version)
                                                .filter(|ver| !ver.is_empty());
                                            let upd_label = avail_clean
                                                .map(|ver| format!("Update (v{ver})"))
                                                .unwrap_or_else(|| "Update".to_string());
                                            this.child(
                                                Button::new("detail-update")
                                                    .primary()
                                                    .icon(IconName::ArrowUp)
                                                    .label(upd_label)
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
                                    let is_fav = state.is_catalog_app_favorited(&app);
                                    let v_fav = view.clone();
                                    let app_for_fav = app.clone();
                                    let gold = cx.theme().warning;
                                    this.child(
                                        h_flex()
                                            .gap_2()
                                            .flex_wrap()
                                            .child(
                                                Button::new("detail-favorite-toggle")
                                                    .outline()
                                                    .small()
                                                    .label(if is_fav {
                                                        "★ Favorited"
                                                    } else {
                                                        "☆ Favorite"
                                                    })
                                                    .when(is_fav, |b| b.text_color(gold))
                                                    .tooltip(if is_fav {
                                                        "Remove from Favorites"
                                                    } else {
                                                        "Bookmark this app in your Favorites list"
                                                    })
                                                    .on_click(move |_, _, cx| {
                                                        let a = app_for_fav.clone();
                                                        v_fav.update(cx, |this, cx| {
                                                            this.toggle_favorite_catalog(&a, cx);
                                                        });
                                                    }),
                                            )
                                            .when_some(
                                                active_source.zip(preferred_pkg_id.clone()).and_then(
                                                    |(src, id)| match src {
                                                        PackageSourceKind::Winget
                                                            if altair_pm::validate_package_identifier(
                                                                &id,
                                                                "package ID",
                                                            )
                                                            .is_ok() =>
                                                        {
                                                            Some(format!(
                                                                "winget install --id {id} --exact"
                                                            ))
                                                        }
                                                        PackageSourceKind::Scoop
                                                            if altair_pm::validate_scoop_target(&id)
                                                                .is_ok() =>
                                                        {
                                                            Some(format!("scoop install {id}"))
                                                        }
                                                        PackageSourceKind::Chocolatey
                                                            if altair_pm::validate_package_identifier(
                                                                &id,
                                                                "package ID",
                                                            )
                                                            .is_ok() =>
                                                        {
                                                            Some(format!("choco install {id} -y"))
                                                        }
                                                        _ => None,
                                                    },
                                                ),
                                                |this, cmd_str| {
                                                    let v_cmd = view.clone();
                                                    this.child(
                                                        Button::new("detail-copy-install-cmd")
                                                            .outline()
                                                            .small()
                                                            .icon(IconName::Terminal)
                                                            .label("Copy CLI")
                                                            .tooltip(format!("Copy `{cmd_str}`"))
                                                            .on_click(move |_, _, cx| {
                                                                cx.write_to_clipboard(
                                                                    ClipboardItem::new_string(
                                                                        cmd_str.clone(),
                                                                    ),
                                                                );
                                                                let shown = cmd_str.clone();
                                                                v_cmd.update(cx, |app, cx| {
                                                                    app.push_toast(
                                                                        None,
                                                                        format!("Copied: {shown}"),
                                                                        Some(ToastLevel::Success),
                                                                        cx,
                                                                    );
                                                                });
                                                            }),
                                                    )
                                                },
                                            )
                                            .when_some(
                                                altair_core::build_smart_share_url(&app),
                                                |this, share_url| {
                                                    let v_share = view.clone();
                                                    let app_nm = app.name.clone();
                                                    this.child(
                                                        Button::new("detail-copy-share-link")
                                                            .outline()
                                                            .small()
                                                            .icon(IconName::Link2)
                                                            .label("Share Link")
                                                            .tooltip(state.t("share-tooltip-smart"))
                                                            .on_click(move |_, _, cx| {
                                                                cx.write_to_clipboard(
                                                                    ClipboardItem::new_string(
                                                                        share_url.clone(),
                                                                    ),
                                                                );
                                                                let nm = app_nm.clone();
                                                                v_share.update(cx, |app, cx| {
                                                                    let msg = app.state.tf(
                                                                        "share-copied-toast",
                                                                        &[(
                                                                            "app",
                                                                            altair_core::FluentValue::from(nm),
                                                                        )],
                                                                    );
                                                                    app.push_toast(
                                                                        None,
                                                                        msg,
                                                                        Some(ToastLevel::Success),
                                                                        cx,
                                                                    );
                                                                });
                                                            }),
                                                    )
                                                },
                                            )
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
                                                        .small()
                                                        .icon(IconName::Bookmark)
                                                        .label(if is_pinned { "Unpin Version" } else { "Pin Version" })
                                                        .tooltip(if is_pinned {
                                                            "Release held version so future updates are allowed"
                                                        } else {
                                                            "Hold installed version so automatic updates are skipped"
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
                                                        .small()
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
                                                        .small()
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
                                                        .small()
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
                                                        .small()
                                                        .icon(IconName::Box)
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
                                            .when(
                                                installed.is_none()
                                                    && !active_source.is_some_and(|src| {
                                                        src == PackageSourceKind::Scoop
                                                            || src.is_dev_tool()
                                                    }),
                                                |this| {
                                                    this.child(
                                                        Button::new("detail-interactive")
                                                            .outline()
                                                            .small()
                                                            .icon(IconName::Terminal)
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
                                                },
                                            )
                                            .when(
                                                installed.is_some_and(|i| {
                                                    !i.is_altair_app()
                                                        && !i.source.is_dev_tool()
                                                        && (i.source == PackageSourceKind::Unknown
                                                            || i.effective_update_source()
                                                                == PackageSourceKind::GitHub
                                                            || github_repo.is_some()
                                                            || state
                                                                .custom_or_catalog_github_repo(i)
                                                                .is_some())
                                                }) && preferred_pkg_id.is_some(),
                                                |this| {
                                                    let v_gh = view.clone();
                                                    let pid_gh = preferred_pkg_id.clone().unwrap_or_default();
                                                    let hint_gh = installed
                                                        .and_then(|i| state.suggested_github_hint_for(i))
                                                        .map(str::to_string);
                                                    let slug_gh = app.slug.clone();
                                                    let repo_gh = github_repo.clone();
                                                    this.child(
                                                        Button::new("detail-track-gh")
                                                            .outline()
                                                            .small()
                                                            .icon(IconName::Github)
                                                            .label(if repo_gh.is_some() {
                                                                "GitHub Repo"
                                                            } else {
                                                                "Track GitHub"
                                                            })
                                                            .tooltip("Link a GitHub repository to check & install updates for this unmanaged app")
                                                            .on_click(move |_, window, cx| {
                                                                let p = pid_gh.clone();
                                                                let h = hint_gh.clone();
                                                                let s = slug_gh.clone();
                                                                let r = repo_gh.clone();
                                                                v_gh.update(cx, |this, cx| {
                                                                    this.state.detail_tab = AppDetailTab::Sources;
                                                                    this.sync_detail_github_input(
                                                                        &p,
                                                                        r.as_deref().or(h.as_deref()),
                                                                        window,
                                                                        cx,
                                                                    );
                                                                    if let Some(repo) = r.as_deref() {
                                                                        this.fetch_release_notes_if_needed(&s, repo, cx);
                                                                    }
                                                                });
                                                            }),
                                                    )
                                                },
                                            )
                                            .when_some(preferred_pkg_id.clone(), |this, pid| {
                                                let pid_sync = pid;
                                                let src_sync = active_source;
                                                let slug_sync = app.slug.clone();
                                                this.child({
                                                    let opts_btn = Button::new("detail-opts-toggle");
                                                    let opts_btn = if state.detail_options_open
                                                        || has_custom_pkg_opts
                                                    {
                                                        opts_btn.primary()
                                                    } else {
                                                        opts_btn.outline()
                                                    };
                                                    opts_btn
                                                        .small()
                                                        .icon(IconName::Settings)
                                                        .label(if state.detail_options_open {
                                                            "Hide Options"
                                                        } else if has_custom_pkg_opts {
                                                            "Custom Options"
                                                        } else {
                                                            "Install Options"
                                                        })
                                                        .tooltip("Customize & remember per-package source, mode, scope, arch, flags, and shortcut rules across updates")
                                                        .on_click(move |_, window, cx| {
                                                            let pid_inner = pid_sync.clone();
                                                            let slug_inner = slug_sync.clone();
                                                            v_opts.update(cx, |this, cx| {
                                                                this.state.detail_options_open =
                                                                    !this.state.detail_options_open;
                                                                if this.state.detail_options_open {
                                                                    this.sync_detail_option_inputs(
                                                                        &pid_inner, window, cx,
                                                                    );
                                                                    if src_sync == Some(PackageSourceKind::GitHub) {
                                                                        this.fetch_github_versions(&pid_inner, cx);
                                                                        this.fetch_release_notes_if_needed(
                                                                            &slug_inner,
                                                                            &pid_inner,
                                                                            cx,
                                                                        );
                                                                    }
                                                                } else {
                                                                    cx.notify();
                                                                }
                                                            });
                                                        })
                                                })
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
        .when(state.detail_options_open, |this| {
            if let (Some(src), Some(pid)) = (active_source, preferred_pkg_id.as_deref()) {
                this.child(render_detail_options_panel(
                    app_root,
                    &app,
                    src,
                    pid,
                    saved_pkg_opts.as_ref(),
                    installed.is_some(),
                    view.clone(),
                    cx,
                ))
            } else {
                this
            }
        })
        .child(
            TabBar::new("detail-tabs")
                .selected_index(match state.detail_tab {
                    AppDetailTab::Overview => 0,
                    AppDetailTab::WhatsNew => 1,
                    AppDetailTab::Sources => 2,
                    AppDetailTab::Specs => 3,
                })
                .on_click(move |idx, window, cx| {
                    let slug = app_slug4.clone();
                    let repo = github_repo.clone();
                    v_tabs.update(cx, |this, cx| {
                        this.state.detail_tab = match *idx {
                            0 => AppDetailTab::Overview,
                            1 => {
                                if let Some(r) = &repo {
                                    this.fetch_release_notes_if_needed(&slug, r, cx);
                                    this.fetch_github_versions(r, cx);
                                }
                                AppDetailTab::WhatsNew
                            }
                            2 => {
                                if let Some(pid) = &preferred_pkg_id {
                                    let r = github_repo.as_deref();
                                    this.sync_detail_github_input(pid, r, window, cx);
                                }
                                AppDetailTab::Sources
                            }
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
        .child(render_detail_tab_body(app_root, &app, view, cx));

    sticky_page(
        "scroll-detail",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
    .into_any_element()
}
