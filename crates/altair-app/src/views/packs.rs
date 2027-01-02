use crate::app::AltairApp;
use crate::components::{
    animate_pop_in, app_squircle_icon_with_cache, badge_pill, hover_card_div, sticky_page,
};
use altair_core::{AltairBundle, BundleAppEntry};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;

/// Screen 7: Built-in Starter Packs, Custom User Packs, & Import/Export Bundles.
pub fn render_packs(app: &AltairApp, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let state = &app.state;
    let v_new = view.clone();
    let v_import = view.clone();
    let v_import_install = view.clone();
    let v_export = view.clone();
    let v_gist = view.clone();
    let v_gist_install = view.clone();

    let header = v_flex()
        .gap_3()
        .w_full()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child(state.t("packs-title")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(state.t("packs-subtitle")),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("pack-create-new")
                                .primary()
                                .icon(IconName::Package)
                                .label(if state.pack_builder_open {
                                    "Close Pack Builder"
                                } else {
                                    "Create Custom Pack"
                                })
                                .tooltip("Build and save your own curated .toml app stack")
                                .on_click(move |_, window, cx| {
                                    v_new.update(cx, |this, cx| {
                                        if this.state.pack_builder_open {
                                            this.state.pack_builder_open = false;
                                            cx.notify();
                                        } else {
                                            this.open_new_pack_builder(window, cx);
                                        }
                                    });
                                }),
                        )
                        .child(
                            Button::new("bundle-import-install")
                                .outline()
                                .icon(IconName::Download)
                                .label("Import & Install All")
                                .tooltip("Choose an Altair .toml, UniGetUI .ubundle, or WinGet .json bundle and install missing apps")
                                .on_click(move |_, window, cx| {
                                    v_import_install.update(cx, |this, cx| {
                                        this.import_pack_file(true, window, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("bundle-import")
                                .outline()
                                .icon(IconName::Upload)
                                .label("Import Pack (.toml / .ubundle)")
                                .tooltip("Preview & save a local .toml, UniGetUI .ubundle, or WinGet .json bundle into Custom Packs")
                                .on_click(move |_, window, cx| {
                                    v_import.update(cx, |this, cx| {
                                        this.import_pack_file(false, window, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("bundle-export")
                                .ghost()
                                .icon(IconName::FolderOpen)
                                .label("Export My PC")
                                .tooltip("Snapshot your installed PC apps into a portable .toml file")
                                .on_click(move |_, window, cx| {
                                    v_export.update(cx, |this, cx| {
                                        this.export_pc_bundle(false, window, cx)
                                    });
                                }),
                        ),
                ),
        )
        // GitHub Gist / Raw URL Bundle Restore Bar
        .child(
            div()
                .px_4()
                .py_3()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(cx.theme().muted_foreground)
                                .child("Gist / URL Restore"),
                        )
                        .child(div().flex_1().min_w(px(240.0)).child(Input::new(&app.gist_url_input).cleanable(true)))
                        .child(
                            Button::new("gist-restore-preview")
                                .outline()
                                .small()
                                .loading(state.gist_loading)
                                .label("Load Gist")
                                .tooltip("Fetch and preview a pack from GitHub Gist or raw URL")
                                .on_click(move |_, window, cx| {
                                    v_gist.update(cx, |this, cx| {
                                        this.import_gist_bundle(false, window, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("gist-restore-install")
                                .primary()
                                .small()
                                .loading(state.gist_loading)
                                .icon(IconName::Download)
                                .label("Restore & Install All")
                                .tooltip("Download Gist bundle and install all missing apps")
                                .on_click(move |_, window, cx| {
                                    v_gist_install.update(cx, |this, cx| {
                                        this.import_gist_bundle(true, window, cx)
                                    });
                                }),
                        ),
                ),
        );

    let body =
        v_flex()
            .gap_6()
            .w_full()
            // Imported Pack Preview Card
            .when_some(state.imported_pack_preview.as_ref(), |this, imported| {
                this.child(render_imported_preview(imported, state, view.clone(), cx))
            })
            // Custom Pack Builder
            .when(state.pack_builder_open, |this| {
                this.child(render_pack_builder(app, view.clone(), cx))
            })
            // User Custom Packs
            .when(!state.custom_packs.is_empty(), |this| {
                this.child(render_custom_packs_section(state, view.clone(), cx))
            })
            // Built-in Starter Packs
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child("Built-in Curated Starter Packs"),
                    )
                    .child(div().grid().grid_cols(2).gap_4().children(
                        state.starter_packs.iter().map(|pack| {
                            let apps: Vec<_> = pack
                                .app_slugs
                                .iter()
                                .filter_map(|slug| {
                                    state.curated_apps.iter().find(|a| &a.slug == slug)
                                })
                                .collect();
                            let installed_count = apps
                                .iter()
                                .filter(|a| state.find_installed_for_app(a).is_some())
                                .count();
                            let slugs = pack.app_slugs.clone();
                            let v_install = view.clone();

                            hover_card_div(
                                SharedString::from(format!("pack-builtin-{}", pack.slug)),
                                cx,
                            )
                            .p_5()
                            .rounded(px(14.0))
                            .child(
                                v_flex()
                                    .gap_4()
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_start()
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_lg()
                                                            .font_bold()
                                                            .text_color(cx.theme().foreground)
                                                            .child(state.localized_pack_name(pack)),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().accent)
                                                            .font_medium()
                                                            .child(
                                                                state.localized_pack_tagline(pack),
                                                            ),
                                                    ),
                                            )
                                            .child(badge_pill(
                                                &format!(
                                                    "{installed_count}/{} installed",
                                                    apps.len()
                                                ),
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(state.localized_pack_description(pack)),
                                    )
                                    .child(h_flex().gap_2().flex_wrap().children(apps.iter().map(
                                        |app| {
                                            let slug = app.slug.clone();
                                            let v_det = view.clone();
                                            div()
                                                .id(SharedString::from(format!(
                                                    "pack-{}-{}",
                                                    pack.slug, app.slug
                                                )))
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded(px(10.0))
                                                .bg(cx.theme().secondary)
                                                .cursor_pointer()
                                                .on_click(move |_, _, cx| {
                                                    let s = slug.clone();
                                                    v_det.update(cx, |this, cx| {
                                                        this.open_app_detail(&s, cx)
                                                    });
                                                })
                                                .child(
                                                    h_flex()
                                                        .gap_2()
                                                        .items_center()
                                                        .child(app_squircle_icon_with_cache(
                                                            app,
                                                            state
                                                                .icon_paths
                                                                .get(&app.slug)
                                                                .map(|p| p.as_path()),
                                                            22.0,
                                                        ))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().foreground)
                                                                .child(app.name.clone()),
                                                        ),
                                                )
                                        },
                                    )))
                                    .child(
                                        h_flex().justify_end().child(
                                            Button::new(SharedString::from(format!(
                                                "pack-install-{}",
                                                pack.slug
                                            )))
                                            .primary()
                                            .icon(IconName::Download)
                                            .label("Install Missing Apps")
                                            .on_click(move |_, window, cx| {
                                                let list = slugs.clone();
                                                v_install.update(cx, |this, cx| {
                                                    this.install_pack(&list, window, cx)
                                                });
                                            }),
                                        ),
                                    ),
                            )
                        }),
                    )),
            );

    sticky_page(
        "scroll-packs",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}

fn render_imported_preview(
    imported: &AltairBundle,
    state: &crate::state::AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let total_entries = imported.apps.len() + imported.dev_tools.len();
    let missing_count = imported
        .all_entries()
        .filter(|entry| {
            !state.installed.iter().any(|i| {
                i.effective_package_id()
                    .eq_ignore_ascii_case(&entry.package_id)
                    || i.id.eq_ignore_ascii_case(&entry.package_id)
            })
        })
        .count();
    let bundle_missing = imported.clone();
    let bundle_all = imported.clone();
    let bundle_save = imported.clone();
    let v_miss = view.clone();
    let v_all = view.clone();
    let v_dl = view.clone();
    let v_close = view;

    div()
        .p_5()
        .rounded(px(14.0))
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().primary.opacity(0.65))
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
                                    div()
                                        .text_base()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(format!(
                                            "Imported Pack: {} ({total_entries} packages{}, {} missing)",
                                            imported.meta.name,
                                            if imported.dev_tools.is_empty() {
                                                String::new()
                                            } else {
                                                format!(", incl. {} dev tool(s)", imported.dev_tools.len())
                                            },
                                            missing_count
                                        )),
                                )
                                .when_some(imported.meta.description.as_ref(), |this, desc| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(desc.clone()),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child(
                                    Button::new("imp-install-missing")
                                        .primary()
                                        .small()
                                        .icon(IconName::Download)
                                        .label(format!("Install All Missing ({missing_count})"))
                                        .on_click(move |_, window, cx| {
                                            let b = bundle_missing.clone();
                                            v_miss.update(cx, |this, cx| {
                                                this.install_bundle_apps(&b, false, window, cx)
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("imp-install-all")
                                        .outline()
                                        .small()
                                        .label("Reinstall All")
                                        .on_click(move |_, window, cx| {
                                            let b = bundle_all.clone();
                                            v_all.update(cx, |this, cx| {
                                                this.install_bundle_apps(&b, true, window, cx)
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("imp-download")
                                        .ghost()
                                        .small()
                                        .label("Save Copy (.toml)")
                                        .on_click(move |_, window, cx| {
                                            let b = bundle_save.clone();
                                            v_dl.update(cx, |this, cx| {
                                                this.download_pack_file(b, window, cx)
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("imp-dismiss")
                                        .outline()
                                        .small()
                                        .label("Dismiss")
                                        .on_click(move |_, _, cx| {
                                            v_close.update(cx, |this, cx| {
                                                this.state.imported_pack_preview = None;
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .children(imported.all_entries().map(|entry| {
                            badge_pill(
                                &format!(
                                    "[{}] {} ({})",
                                    entry.source.display_name(),
                                    entry.name,
                                    entry.package_id
                                ),
                                cx.theme().foreground,
                                cx.theme().popover,
                            )
                        })),
                ),
        )
}

fn render_pack_builder(app: &AltairApp, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let state = &app.state;
    let needle = state.pack_builder_query.trim().to_ascii_lowercase();
    let selected_ids: HashSet<String> = state
        .pack_draft_apps
        .iter()
        .map(|a| a.package_id.to_ascii_lowercase())
        .collect();

    let mut candidate_entries: Vec<BundleAppEntry> = Vec::new();
    let mut seen_ids = HashSet::new();

    for curated in &state.curated_apps {
        if let Some(entry) = BundleAppEntry::from_catalog_app(curated) {
            let key = entry.package_id.to_ascii_lowercase();
            if (needle.is_empty()
                || entry.name.to_ascii_lowercase().contains(&needle)
                || key.contains(&needle))
                && seen_ids.insert(key)
            {
                candidate_entries.push(entry);
            }
        }
    }
    for inst in &state.installed {
        if let Some(entry) = BundleAppEntry::from_installed_app(inst) {
            let key = entry.package_id.to_ascii_lowercase();
            if (needle.is_empty()
                || entry.name.to_ascii_lowercase().contains(&needle)
                || key.contains(&needle))
                && seen_ids.insert(key)
            {
                candidate_entries.push(entry);
            }
        }
    }

    let raw_query = state.pack_builder_query.trim().to_string();
    let looks_like_id =
        !raw_query.is_empty() && !raw_query.contains(' ') && raw_query.contains('.');

    let v_save = view.clone();
    let v_save_dl = view.clone();
    let v_save_inst = view.clone();
    let v_cancel = view.clone();
    let v_add_raw = view.clone();

    let builder = div()
        .p_5()
        .rounded(px(14.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().primary.opacity(0.65))
        .child(
            v_flex()
                .gap_4()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_base()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child(if state.pack_draft_id.is_some() {
                                    "Edit Custom Pack"
                                } else {
                                    "Build Your Custom App Pack"
                                }),
                        )
                        .child(badge_pill(
                            &format!(
                                "{} selected",
                                crate::components::pluralize(
                                    state.pack_draft_apps.len(),
                                    "app",
                                    "apps"
                                )
                            ),
                            cx.theme().accent,
                            cx.theme().accent.opacity(0.16),
                        )),
                )
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap_3()
                        .child(Input::new(&app.pack_name_input).cleanable(true))
                        .child(Input::new(&app.pack_desc_input).cleanable(true)),
                )
                .when(!state.pack_draft_apps.is_empty(), |this| {
                    this.child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Apps in this pack (click to remove):"),
                            )
                            .child(h_flex().gap_1p5().flex_wrap().children(
                                state.pack_draft_apps.iter().map(|entry| {
                                    let pkg_id = entry.package_id.clone();
                                    let v_rem = view.clone();
                                    Button::new(SharedString::from(format!(
                                        "draft-rem-{}",
                                        entry.package_id
                                    )))
                                    .secondary()
                                    .xsmall()
                                    .label(format!("{}  ×", entry.name))
                                    .on_click(
                                        move |_, _, cx| {
                                            let id = pkg_id.clone();
                                            v_rem.update(cx, |this, cx| {
                                                this.remove_app_from_pack_draft(&id, cx)
                                            });
                                        },
                                    )
                                }),
                            )),
                    )
                })
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .child(Input::new(&app.pack_search_input).cleanable(true)),
                        )
                        .when(looks_like_id, |this| {
                            let id_to_add = raw_query.clone();
                            this.child(
                                Button::new("draft-add-raw-id")
                                    .outline()
                                    .small()
                                    .label(format!("Add WinGet ID '{id_to_add}'"))
                                    .on_click(move |_, _, cx| {
                                        let id = id_to_add.clone();
                                        v_add_raw.update(cx, |this, cx| {
                                            this.add_winget_id_to_pack_draft(&id, cx)
                                        });
                                    }),
                            )
                        }),
                )
                .child({
                    let total_candidates = candidate_entries.len();
                    let show_all_picks = state.pack_picker_show_all;
                    let pick_limit = if show_all_picks { total_candidates } else { 24 };
                    let v_more_picks = view.clone();
                    v_flex()
                        .gap_2()
                        .child(div().grid().grid_cols(3).gap_2().children(
                            candidate_entries.into_iter().take(pick_limit).map(|entry| {
                                let already =
                                    selected_ids.contains(&entry.package_id.to_ascii_lowercase());
                                let entry_clone = entry.clone();
                                let v_pick = view.clone();
                                div()
                                    .id(SharedString::from(format!(
                                        "pack-pick-{}",
                                        entry.package_id
                                    )))
                                    .px_3()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(if already {
                                        cx.theme().primary.opacity(0.18)
                                    } else {
                                        cx.theme().secondary
                                    })
                                    .border_1()
                                    .border_color(if already {
                                        cx.theme().primary.opacity(0.6)
                                    } else {
                                        cx.theme().border
                                    })
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        let e = entry_clone.clone();
                                        v_pick.update(cx, |this, cx| {
                                            if already {
                                                this.remove_app_from_pack_draft(&e.package_id, cx);
                                            } else {
                                                this.add_app_to_pack_draft(e, cx);
                                            }
                                        });
                                    })
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                v_flex()
                                                    .min_w_0()
                                                    .flex_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_semibold()
                                                            .truncate()
                                                            .text_color(cx.theme().foreground)
                                                            .child(entry.name),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .truncate()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(entry.package_id),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(if already {
                                                        cx.theme().accent
                                                    } else {
                                                        cx.theme().muted_foreground
                                                    })
                                                    .child(if already { "Added" } else { "+ Add" }),
                                            ),
                                    )
                            }),
                        ))
                        .when(total_candidates > 24, |this| {
                            this.child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!(
                                                "Showing {} of {total_candidates} matching apps",
                                                total_candidates.min(pick_limit)
                                            )),
                                    )
                                    .child(
                                        Button::new("draft-toggle-picks")
                                            .outline()
                                            .xsmall()
                                            .label(if show_all_picks {
                                                "Show Top 24".to_string()
                                            } else {
                                                format!("Show All ({total_candidates})")
                                            })
                                            .on_click(move |_, _, cx| {
                                                v_more_picks.update(cx, |this, cx| {
                                                    this.state.pack_picker_show_all =
                                                        !this.state.pack_picker_show_all;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            )
                        })
                })
                .child(
                    h_flex()
                        .justify_end()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("draft-cancel")
                                .outline()
                                .label("Cancel")
                                .on_click(move |_, _, cx| {
                                    v_cancel.update(cx, |this, cx| {
                                        this.state.pack_builder_open = false;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("draft-save")
                                .outline()
                                .label("Save Pack")
                                .on_click(move |_, window, cx| {
                                    v_save.update(cx, |this, cx| {
                                        let _ = this.save_pack_draft(window, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("draft-save-download")
                                .outline()
                                .icon(IconName::FolderOpen)
                                .label("Save & Download (.toml)")
                                .on_click(move |_, window, cx| {
                                    v_save_dl.update(cx, |this, cx| {
                                        if let Some(pack) = this.save_pack_draft(window, cx) {
                                            this.download_pack_file(pack, window, cx);
                                        }
                                    });
                                }),
                        )
                        .child(
                            Button::new("draft-save-install")
                                .primary()
                                .icon(IconName::Download)
                                .label("Save & Install All")
                                .on_click(move |_, window, cx| {
                                    v_save_inst.update(cx, |this, cx| {
                                        if let Some(pack) = this.save_pack_draft(window, cx) {
                                            this.install_bundle_apps(&pack, false, window, cx);
                                        }
                                    });
                                }),
                        ),
                ),
        );
    animate_pop_in(
        "pack-builder-anim",
        state.effective_reduced_motion(),
        builder,
    )
}

fn render_custom_packs_section(
    state: &crate::state::AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    v_flex()
        .gap_3()
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(cx.theme().foreground)
                .child(format!("My Custom Packs ({})", state.custom_packs.len())),
        )
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap_4()
                .children(state.custom_packs.iter().map(|pack| {
                    let slug = pack.file_slug();
                    let installed_count =
                        pack.apps
                            .iter()
                            .filter(|entry| {
                                state.installed.iter().any(|i| {
                                    i.winget_id.as_deref().is_some_and(|id| {
                                        id.eq_ignore_ascii_case(&entry.package_id)
                                    }) || i.id.eq_ignore_ascii_case(&entry.package_id)
                                })
                            })
                            .count();

                    let p_install = pack.clone();
                    let p_dl = pack.clone();
                    let s_edit = slug.clone();
                    let s_del = slug.clone();
                    let v_install = view.clone();
                    let v_dl = view.clone();
                    let v_edit = view.clone();
                    let v_del = view.clone();

                    hover_card_div(SharedString::from(format!("pack-custom-{slug}")), cx)
                        .p_5()
                        .rounded(px(14.0))
                        .border_color(cx.theme().primary.opacity(0.35))
                        .child(
                            v_flex()
                                .gap_3()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_start()
                                        .child(
                                            v_flex()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_lg()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(pack.meta.name.clone()),
                                                )
                                                .when_some(
                                                    pack.meta.description.as_ref(),
                                                    |this, desc| {
                                                        this.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(desc.clone()),
                                                        )
                                                    },
                                                ),
                                        )
                                        .child(badge_pill(
                                            &format!(
                                                "{installed_count}/{} installed",
                                                pack.apps.len()
                                            ),
                                            cx.theme().accent,
                                            cx.theme().accent.opacity(0.14),
                                        )),
                                )
                                .child(h_flex().gap_1p5().flex_wrap().children(
                                    pack.apps.iter().map(|entry| {
                                        badge_pill(
                                            &entry.name,
                                            cx.theme().foreground,
                                            cx.theme().secondary,
                                        )
                                    }),
                                ))
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "cpack-dl-{slug}"
                                                    )))
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::FolderOpen)
                                                    .label("Save File (.toml)")
                                                    .on_click(move |_, window, cx| {
                                                        let b = p_dl.clone();
                                                        v_dl.update(cx, |this, cx| {
                                                            this.download_pack_file(b, window, cx)
                                                        });
                                                    }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "cpack-edit-{slug}"
                                                    )))
                                                    .outline()
                                                    .xsmall()
                                                    .label("Edit")
                                                    .on_click(move |_, window, cx| {
                                                        let id = s_edit.clone();
                                                        v_edit.update(cx, |this, cx| {
                                                            this.edit_custom_pack(&id, window, cx)
                                                        });
                                                    }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "cpack-del-{slug}"
                                                    )))
                                                    .danger()
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(IconName::Trash)
                                                    .on_click(move |_, window, cx| {
                                                        let id = s_del.clone();
                                                        v_del.update(cx, |this, cx| {
                                                            this.delete_custom_pack_by_id(
                                                                &id, window, cx,
                                                            )
                                                        });
                                                    }),
                                                ),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "cpack-inst-{slug}"
                                            )))
                                            .primary()
                                            .small()
                                            .icon(IconName::Download)
                                            .label("Install All")
                                            .on_click(move |_, window, cx| {
                                                let b = p_install.clone();
                                                v_install.update(cx, |this, cx| {
                                                    this.install_bundle_apps(&b, false, window, cx)
                                                });
                                            }),
                                        ),
                                ),
                        )
                })),
        )
}
