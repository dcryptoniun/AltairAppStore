use crate::app::AltairApp;
use crate::components::{animate_pop_in, badge_pill, filter_chip};
use crate::toasts::ToastLevel;
use altair_core::{CatalogApp, InstallScope, PackageInstallOptions, PackageSourceKind, TargetArch};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_detail_options_panel(
    app_root: &AltairApp,
    app: &CatalogApp,
    effective_source: PackageSourceKind,
    pid: &str,
    saved_pkg_opts: Option<&PackageInstallOptions>,
    is_installed: bool,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let cur_opts = saved_pkg_opts.cloned().unwrap_or_default();
    let effective_arch = cur_opts.arch.unwrap_or(state.settings.target_arch);
    let winget_id = app.sources.winget.as_deref();
    let (versions, loading_vers, version_prefix) = match effective_source {
        PackageSourceKind::GitHub => {
            let gh_key = pid.trim().to_ascii_lowercase();
            (
                state
                    .github_versions
                    .get(&gh_key)
                    .cloned()
                    .unwrap_or_default(),
                state.loading_github_versions.as_deref() == Some(gh_key.as_str()),
                "Latest Release",
            )
        }
        PackageSourceKind::Winget => (
            winget_id
                .and_then(|id| state.available_versions.get(id))
                .cloned()
                .unwrap_or_default(),
            winget_id.is_some_and(|id| state.loading_versions.as_deref() == Some(id)),
            "Latest",
        ),
        _ => (Vec::new(), false, "Latest"),
    };

    let mut available_sources: Vec<(PackageSourceKind, String)> = app
        .sources
        .all_entries()
        .into_iter()
        .filter(|(src, _)| state.settings.is_source_enabled(*src))
        .map(|(src, id)| (src, id.to_string()))
        .collect();
    if let Some((dev_src, dev_id)) = crate::state::dev_tool_source_and_id(app)
        && !available_sources.iter().any(|(s, _)| *s == dev_src)
    {
        available_sources.push((dev_src, dev_id.to_string()));
    }

    let is_dev_tool = effective_source.is_dev_tool();

    let github_asset_hints = app.sources.github_asset_hints();
    let resolved_github_asset = (effective_source == PackageSourceKind::GitHub)
        .then(|| {
            state.release_notes.get(&app.slug).and_then(|rel| {
                altair_pm::pick_windows_asset_with_hints(
                    rel,
                    effective_arch,
                    cur_opts.prefer_portable,
                    github_asset_hints.as_ref(),
                )
                .map(|asset| {
                    (
                        rel.tag_name.clone(),
                        asset.name.clone(),
                        altair_pm::classify_github_asset(&asset.name),
                    )
                })
            })
        })
        .flatten();
    let is_github_portable = effective_source == PackageSourceKind::GitHub
        && (cur_opts.prefer_portable
            || resolved_github_asset
                .as_ref()
                .is_some_and(|(_, _, kind)| kind.is_portable()));
    let supports_scope = matches!(
        effective_source,
        PackageSourceKind::Winget | PackageSourceKind::Chocolatey | PackageSourceKind::GitHub
    ) && !is_github_portable;
    let supports_arch = matches!(
        effective_source,
        PackageSourceKind::Winget | PackageSourceKind::GitHub | PackageSourceKind::Scoop
    );
    let supports_shortcuts_or_hash = matches!(
        effective_source,
        PackageSourceKind::Winget
            | PackageSourceKind::Scoop
            | PackageSourceKind::Chocolatey
            | PackageSourceKind::GitHub
    );
    let supports_interactive = matches!(
        effective_source,
        PackageSourceKind::Winget | PackageSourceKind::Chocolatey | PackageSourceKind::GitHub
    ) && !is_github_portable;
    let supports_location = matches!(
        effective_source,
        PackageSourceKind::Winget | PackageSourceKind::GitHub
    );
    let supports_flags = matches!(
        effective_source,
        PackageSourceKind::Winget
            | PackageSourceKind::Scoop
            | PackageSourceKind::Chocolatey
            | PackageSourceKind::GitHub
    ) && !is_github_portable;

    let v_clear_ver = view.clone();
    let v_save = view.clone();
    let v_reset = view.clone();
    let pid_save = pid.to_string();
    let pid_reset = pid.to_string();
    let slug_reset = app.slug.clone();

    let panel = div()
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
                                    "Install & Update Options for {pid} ({effective_source}) — remembered across updates"
                                )),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .when(loading_vers, |b| {
                                    b.child(badge_pill(
                                        if effective_source == PackageSourceKind::GitHub {
                                            "Loading releases..."
                                        } else {
                                            "Loading versions..."
                                        },
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.14),
                                    ))
                                })
                                .child(
                                    Button::new("det-opts-reset")
                                        .outline()
                                        .small()
                                        .label("Reset Defaults")
                                        .on_click(move |_, window, cx| {
                                            let slug_r = slug_reset.clone();
                                            v_reset.update(cx, |this, cx| {
                                                this.save_detail_package_options(
                                                    &slug_r,
                                                    |o| o.preferred_source = None,
                                                    None,
                                                    cx,
                                                );
                                                this.reset_detail_package_options(
                                                    &pid_reset, window, cx,
                                                );
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("det-opts-save")
                                        .primary()
                                        .small()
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
                .when(!is_installed && available_sources.len() > 1, |b| {
                    let v_auto = view.clone();
                    let slug_auto = app.slug.clone();
                    b.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Source:"),
                            )
                            .child(filter_chip(
                                "det-src-auto",
                                "Auto (Global Priority)",
                                cur_opts.preferred_source.is_none(),
                                None,
                                cx,
                                move |_, cx| {
                                    let slug_c = slug_auto.clone();
                                    v_auto.update(cx, |this, cx| {
                                        this.save_detail_package_options(
                                            &slug_c,
                                            |o| o.preferred_source = None,
                                            None,
                                            cx,
                                        );
                                        this.state.selected_install_version = None;
                                    });
                                },
                            ))
                            .children(available_sources.into_iter().map(|(src, src_id)| {
                                let v_src = view.clone();
                                let slug_s = app.slug.clone();
                                let id_sync = src_id.clone();
                                let active = cur_opts.preferred_source == Some(src);
                                filter_chip(
                                    &format!("det-src-{src:?}"),
                                    &src.to_string(),
                                    active,
                                    None,
                                    cx,
                                    move |window, cx| {
                                        let slug_c = slug_s.clone();
                                        let id_c = id_sync.clone();
                                        v_src.update(cx, |this, cx| {
                                            this.save_detail_package_options(
                                                &slug_c,
                                                |o| o.preferred_source = Some(src),
                                                None,
                                                cx,
                                            );
                                            this.state.selected_install_version = None;
                                            this.sync_detail_option_inputs(&id_c, window, cx);
                                            if src == PackageSourceKind::GitHub {
                                                this.fetch_github_versions(&id_c, cx);
                                                this.fetch_release_notes_if_needed(
                                                    &slug_c, &id_c, cx,
                                                );
                                            }
                                        });
                                    },
                                )
                            })),
                    )
                })
                .when(effective_source == PackageSourceKind::GitHub && !is_installed, |b| {
                    let v_auto_mode = view.clone();
                    let v_port_mode = view.clone();
                    let pid_auto = pid.to_string();
                    let pid_port = pid.to_string();
                    b.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Asset Mode:"),
                            )
                            .child(filter_chip(
                                "det-gh-auto",
                                "Auto (Installer / Best Match)",
                                !cur_opts.prefer_portable,
                                None,
                                cx,
                                move |_, cx| {
                                    let p = pid_auto.clone();
                                    v_auto_mode.update(cx, |this, cx| {
                                        this.save_detail_package_options(
                                            &p,
                                            |o| o.prefer_portable = false,
                                            None,
                                            cx,
                                        );
                                    });
                                },
                            ))
                            .child(filter_chip(
                                "det-gh-portable",
                                "Prefer Portable (ZIP / Standalone)",
                                cur_opts.prefer_portable,
                                None,
                                cx,
                                move |_, cx| {
                                    let p = pid_port.clone();
                                    v_port_mode.update(cx, |this, cx| {
                                        this.save_detail_package_options(
                                            &p,
                                            |o| o.prefer_portable = true,
                                            None,
                                            cx,
                                        );
                                    });
                                },
                            ))
                            .when_some(resolved_github_asset.clone(), |row, (tag, name, kind)| {
                                row.child(badge_pill(
                                    &format!("{tag}: {name} [{}]", kind.display_label()),
                                    cx.theme().accent,
                                    cx.theme().accent.opacity(0.14),
                                ))
                            })
                            .when(resolved_github_asset.is_none(), |row| {
                                let has_alt = app
                                    .sources
                                    .all_entries()
                                    .into_iter()
                                    .any(|(s, _)| s != PackageSourceKind::GitHub);
                                row.child(badge_pill(
                                    if state.release_notes.contains_key(&app.slug) {
                                        if has_alt {
                                            "No direct Windows asset in latest release (will auto-fallback)"
                                        } else {
                                            "No compatible Windows asset detected"
                                        }
                                    } else {
                                        "Release asset will resolve on install"
                                    },
                                    cx.theme().muted_foreground,
                                    cx.theme().background,
                                ))
                            }),
                    )
                })
                .when(supports_scope || supports_arch || is_dev_tool || effective_source == PackageSourceKind::Scoop || is_github_portable, |b| {
                    b.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .when(supports_scope, |row| {
                                row.child(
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
                                        let pid_sc = pid.to_string();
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
                            })
                            .when(effective_source == PackageSourceKind::Scoop, |row| {
                                row.child(badge_pill(
                                    "User Scope (Scoop Portable)",
                                    cx.theme().muted_foreground,
                                    cx.theme().background,
                                ))
                            })
                            .when(is_dev_tool, |row| {
                                row.child(badge_pill(
                                    &format!("Isolated Global Tool ({})", effective_source.display_name()),
                                    cx.theme().muted_foreground,
                                    cx.theme().background,
                                ))
                            })
                            .when(is_github_portable, |row| {
                                row.child(badge_pill(
                                    "Per-User Portable Folder",
                                    cx.theme().muted_foreground,
                                    cx.theme().background,
                                ))
                            })
                            .when(supports_arch, |row| {
                                row.child(
                                    div()
                                        .ml_2()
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
                                        let pid_ar = pid.to_string();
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
                                )
                            }),
                    )
                })
                .when(supports_shortcuts_or_hash, |b| {
                    b.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child({
                                let v = view.clone();
                                let p = pid.to_string();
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
                                let p = pid.to_string();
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
                            .when(effective_source != PackageSourceKind::Chocolatey, |row| {
                                let v = view.clone();
                                let p = pid.to_string();
                                row.child(filter_chip(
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
                                ))
                            })
                            .when(supports_interactive, |row| {
                                let v = view.clone();
                                let p = pid.to_string();
                                row.child(filter_chip(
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
                                ))
                            }),
                    )
                })
                .when(!is_installed && !versions.is_empty(), |b| {
                    let total_versions = versions.len();
                    let show_all_vers = state.detail_versions_show_all;
                    let ver_limit = if show_all_vers { total_versions } else { 10 };
                    let v_more_vers = view.clone();
                    b.child(
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .items_center()
                            .child(filter_chip(
                                "ver-latest",
                                version_prefix,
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
                            .children(versions.into_iter().take(ver_limit).map(|ver| {
                                let v_pick = view.clone();
                                let ver_click = ver.clone();
                                let active =
                                    state.selected_install_version.as_deref() == Some(ver.as_str());
                                filter_chip(
                                    &format!("ver-{ver}"),
                                    &ver,
                                    active,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        let picked = ver_click.clone();
                                        v_pick.update(cx, |this, cx| {
                                            this.state.selected_install_version = Some(picked);
                                            cx.notify();
                                        });
                                    },
                                )
                            }))
                            .when(total_versions > 10, |this| {
                                this.child(
                                    Button::new("det-ver-toggle-all")
                                        .outline()
                                        .small()
                                        .label(if show_all_vers {
                                            "Show Top 10".to_string()
                                        } else {
                                            format!("All {total_versions} versions")
                                        })
                                        .on_click(move |_, _, cx| {
                                            v_more_vers.update(cx, |this, cx| {
                                                this.state.detail_versions_show_all =
                                                    !this.state.detail_versions_show_all;
                                                cx.notify();
                                            });
                                        }),
                                )
                            }),
                    )
                })
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(match effective_source {
                            PackageSourceKind::GitHub if is_github_portable => {
                                "Custom Location sets the portable extract folder (default: %LOCALAPPDATA%\\Programs\\AltairPortable). Custom Flags are not needed for portable archives."
                            }
                            PackageSourceKind::GitHub => {
                                "Custom Location sets INSTALLDIR/destination where supported. Custom Flags override automatic Inno/NSIS/MSI/Burn silent arguments."
                            }
                            PackageSourceKind::Scoop => {
                                "Scoop manages its own user portable directory automatically. Extra install flags are not used for Scoop manifests."
                            }
                            PackageSourceKind::Chocolatey => {
                                "Chocolatey chooses its installer directory natively. Custom Flags are forwarded via --install-arguments."
                            }
                            PackageSourceKind::MsStore => {
                                "Microsoft Store installs per-user MSIX packages cleanly via WinGet (`--source msstore`). Custom locations and extra installer flags do not apply."
                            }
                            _ if effective_source.is_dev_tool() => {
                                "This developer CLI runtime manages tool isolation and binary shims automatically. No desktop installer scope, shortcuts, or custom flags apply."
                            }
                            _ => {
                                "WinGet passes Custom Location via --location and Custom Flags via --override."
                            }
                        }),
                )
                .when(supports_location || supports_flags, |b| {
                    let v_browse = view.clone();
                    let v_lock = view.clone();
                    let v_use_cur = view.clone();
                    let pid_browse = pid.to_string();
                    let pid_lock = pid.to_string();
                    let pid_cur = pid.to_string();
                    let detected_loc = state
                        .find_installed_for_app(app)
                        .and_then(|i| i.install_location.clone());
                    let is_locked = cur_opts.lock_location;
                    b.child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(if supports_location && supports_flags {
                                        2
                                    } else {
                                        1
                                    })
                                    .gap_3()
                                    .when(supports_location, |g| {
                                        g.child(
                                            h_flex()
                                                .gap_1p5()
                                                .items_center()
                                                .child(
                                                    div().flex_1().min_w_0().child(
                                                        Input::new(&app_root.detail_location_input)
                                                            .cleanable(true),
                                                    ),
                                                )
                                                .child(
                                                    Button::new("det-loc-browse")
                                                        .outline()
                                                        .small()
                                                        .icon(IconName::FolderOpen)
                                                        .tooltip("Browse for a custom install folder and lock updates to it")
                                                        .on_click(move |_, window, cx| {
                                                            let p = pid_browse.clone();
                                                            v_browse.update(cx, |this, cx| {
                                                                this.pick_detail_custom_location(
                                                                    p, window, cx,
                                                                );
                                                            });
                                                        }),
                                                ),
                                        )
                                    })
                                    .when(supports_flags, |g| {
                                        g.child(
                                            Input::new(&app_root.detail_override_input)
                                                .cleanable(true),
                                        )
                                    }),
                            )
                            .when(supports_location, |box_el| {
                                let cur_loc_for_lock = detected_loc.clone();
                                let cur_loc_for_btn = detected_loc.clone();
                                box_el.child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_wrap()
                                        .child(filter_chip(
                                            "det-opt-lock-loc",
                                            if is_locked {
                                                "Location Locked"
                                            } else {
                                                "Lock Location"
                                            },
                                            is_locked,
                                            Some(IconName::Lock),
                                            cx,
                                            move |_, cx| {
                                                let p = pid_lock.clone();
                                                let d = cur_loc_for_lock.clone();
                                                v_lock.update(cx, |this, cx| {
                                                    let typed = this
                                                        .detail_location_input
                                                        .read(cx)
                                                        .value()
                                                        .trim()
                                                        .to_string();
                                                    let fallback = if !typed.is_empty() {
                                                        Some(typed)
                                                    } else {
                                                        d
                                                    };
                                                    this.toggle_lock_app_location(
                                                        &p,
                                                        fallback.as_deref(),
                                                        cx,
                                                    );
                                                });
                                            },
                                        ))
                                        .when_some(cur_loc_for_btn, |row, cur| {
                                            let cur_disp = cur.clone();
                                            row.child(
                                                Button::new("det-loc-use-cur")
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(IconName::Folder)
                                                    .label("Use Current Folder")
                                                    .tooltip(SharedString::from(format!(
                                                        "Lock updates to detected folder: {cur_disp}"
                                                    )))
                                                    .on_click(move |_, window, cx| {
                                                        let p = pid_cur.clone();
                                                        let c = cur.clone();
                                                        v_use_cur.update(cx, |this, cx| {
                                                            this.detail_location_input.update(
                                                                cx,
                                                                |inp, cx| {
                                                                    inp.set_value(
                                                                        c.clone(),
                                                                        window,
                                                                        cx,
                                                                    )
                                                                },
                                                            );
                                                            this.save_detail_package_options(
                                                                &p,
                                                                |o| {
                                                                    o.custom_location = Some(c);
                                                                    o.lock_location = true;
                                                                },
                                                                None,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                        }),
                                )
                            })
                            .when(effective_source == PackageSourceKind::GitHub, |box_el| {
                                box_el
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Preserve Data:"),
                                            )
                                            .children(
                                                [
                                                    ("Global Default", None),
                                                    ("Always Preserve", Some(true)),
                                                    ("Clean Overwrite", Some(false)),
                                                ]
                                                .into_iter()
                                                .map(|(lbl, val)| {
                                                    let v = view.clone();
                                                    let p = pid.to_string();
                                                    filter_chip(
                                                        &format!("det-preserve-{lbl}"),
                                                        lbl,
                                                        cur_opts.preserve_data_on_update == val,
                                                        None,
                                                        cx,
                                                        move |_, cx| {
                                                            let id = p.clone();
                                                            v.update(cx, |this, cx| {
                                                                this.save_detail_package_options(
                                                                    &id,
                                                                    |o| {
                                                                        o.preserve_data_on_update =
                                                                            val
                                                                    },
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
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Pre-Update Backup:"),
                                            )
                                            .children(
                                                [
                                                    ("Global Default", None),
                                                    (
                                                        "Off",
                                                        Some(
                                                            altair_core::PortableUpdateBackupMode::Off,
                                                        ),
                                                    ),
                                                    (
                                                        "Data Only",
                                                        Some(
                                                            altair_core::PortableUpdateBackupMode::DataOnly,
                                                        ),
                                                    ),
                                                    (
                                                        "Full Snapshot",
                                                        Some(
                                                            altair_core::PortableUpdateBackupMode::FullSnapshot,
                                                        ),
                                                    ),
                                                ]
                                                .into_iter()
                                                .map(|(lbl, mode)| {
                                                    let v = view.clone();
                                                    let p = pid.to_string();
                                                    filter_chip(
                                                        &format!("det-bkp-{lbl}"),
                                                        lbl,
                                                        cur_opts.portable_backup_mode == mode,
                                                        None,
                                                        cx,
                                                        move |_, cx| {
                                                            let id = p.clone();
                                                            v.update(cx, |this, cx| {
                                                                this.save_detail_package_options(
                                                                    &id,
                                                                    |o| {
                                                                        o.portable_backup_mode =
                                                                            mode
                                                                    },
                                                                    None,
                                                                    cx,
                                                                );
                                                            });
                                                        },
                                                    )
                                                }),
                                            ),
                                    )
                            }),
                    )
                }),
        );
    animate_pop_in("det-opts-anim", state.effective_reduced_motion(), panel)
}
