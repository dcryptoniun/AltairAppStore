use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill, filter_chip_with_hint,
};
use altair_core::{BackupFormat, BackupSchedule};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{field_label, settings_section, toggle_row};

pub(super) fn render_backup_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    v_flex()
        .gap_4()
        .w_full()
        .child(render_app_settings_backup_section(
            app_root,
            view.clone(),
            cx,
        ))
        .child(render_backup_section(app_root, view, cx))
}

#[inline(never)]
fn render_app_settings_backup_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let cfg_path = state.paths.config_path().display().to_string();
    let v_backup = view.clone();
    let v_export = view.clone();
    let v_import = view.clone();
    let v_open = view;
    settings_section(
        "App Settings Backup, Export & Import",
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Back up, export, or restore your Altair configuration (`settings.toml`) — including theme, layout, update policy, Smart Guards, enabled providers, pinned/ignored apps, and shortcuts. Importing automatically saves a safety backup of your current settings first. GitHub tokens stored in Windows Credential Manager are never exported."),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(badge_pill(
                        &format!("Config: {cfg_path}"),
                        cx.theme().muted_foreground,
                        cx.theme().secondary,
                    ))
                    .child(badge_pill(
                        if state.paths.is_portable {
                            "Portable Profile"
                        } else {
                            "Standard Profile"
                        },
                        cx.theme().accent,
                        cx.theme().accent.opacity(0.14),
                    )),
            )
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("set-cfg-backup-now")
                            .primary()
                            .small()
                            .icon(IconName::Archive)
                            .label("Backup Settings Now")
                            .tooltip("Save a timestamped altair-settings-*.toml snapshot in the backups folder")
                            .on_click(move |_, _, cx| {
                                v_backup.update(cx, |app, cx| {
                                    app.backup_settings_now(cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("set-cfg-export")
                            .outline()
                            .small()
                            .icon(IconName::Download)
                            .label("Export Settings (.toml)...")
                            .tooltip("Export your current Altair settings to a chosen .toml file")
                            .on_click(move |_, window, cx| {
                                v_export.update(cx, |app, cx| {
                                    app.export_settings_file(window, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("set-cfg-import")
                            .outline()
                            .small()
                            .icon(IconName::Upload)
                            .label("Import Settings (.toml)...")
                            .tooltip("Load a saved .toml settings file (backs up current settings automatically first)")
                            .on_click(move |_, window, cx| {
                                v_import.update(cx, |app, cx| {
                                    app.import_settings_file(window, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("set-cfg-open-folder")
                            .outline()
                            .small()
                            .icon(IconName::FolderOpen)
                            .label("Open Backups Folder")
                            .tooltip("Open local backups folder containing package and settings snapshots")
                            .on_click(move |_, _, cx| {
                                v_open.update(cx, |app, cx| {
                                    app.open_backup_directory(cx);
                                });
                            }),
                    ),
            ),
        cx,
    )
    .into_any_element()
}

#[inline(never)]
fn render_backup_section(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let v_b_now = view.clone();
    let v_b_gist = view.clone();
    let v_b_browser = view.clone();
    let v_b_open = view.clone();
    let v_b_verify = view.clone();
    let v_b_restore = view.clone();
    let last_backup_lbl = s
        .backup_last_run_utc
        .as_deref()
        .map(|ts| {
            let short: String = ts.chars().take(19).collect();
            format!("Last backup: {short}")
        })
        .unwrap_or_else(|| "No backup created yet".to_string());

    let retention_note = if s.backup_append_timestamp && s.backup_retention_count > 0 {
        format!(
            "Retention policy: After a new timestamped backup commits safely, older matching files beyond Keep {} are pruned automatically.",
            s.backup_retention_count
        )
    } else if !s.backup_append_timestamp {
        "Single-file mode: Without timestamps enabled, each run replaces the same backup filename in place."
            .to_string()
    } else {
        "Unlimited retention: All timestamped backup files are kept without automatic pruning."
            .to_string()
    };

    settings_section(
        "Installed Packages Backup & Cloud Sync",
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Automatically back up your installed desktop apps and global dev tools locally (.toml and/or UniGetUI-compatible .ubundle) and optionally sync to a Secret GitHub Gist."),
            )
            .child(toggle_row(
                "backup-enabled",
                "Enable automatic scheduled backups",
                s.backup_enabled,
                Some("Runs automatically after inventory scans and during background Task Scheduler checks when due"),
                cx,
                {
                    let v = view.clone();
                    move |enabled, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.backup_enabled = enabled;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Scheduled Package Backup",
                                if enabled { "Enabled" } else { "Disabled" },
                            );
                            if enabled {
                                app.maybe_run_scheduled_backup(cx);
                            }
                            cx.notify();
                        });
                    }
                },
            ))
            .child(render_backup_selectors(s, view.clone(), cx))
            .child(
                h_flex()
                    .gap_2()
                    .p_2p5()
                    .items_center()
                    .rounded(px(8.0))
                    .bg(cx.theme().secondary.opacity(0.65))
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        gpui_kit::component::Icon::new(IconName::Info)
                            .small()
                            .text_color(cx.theme().accent),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(retention_note),
                    ),
            )
            .child(toggle_row(
                "backup-timestamp",
                "Append timestamp to backup filenames",
                s.backup_append_timestamp,
                Some("Enabled by default: appends YYYY-MM-DD-HH-MM-SS so each backup keeps versioned history instead of overwriting one file"),
                cx,
                {
                    let v = view.clone();
                    move |enabled, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.backup_append_timestamp = enabled;
                            app.state.save_settings();
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "backup-prefs",
                "Include pinned, ignored, skipped & per-app install preferences",
                s.backup_include_preferences,
                Some("Embeds pinned_packages, ignored_packages, skipped_versions, custom_github_repos & package_options into [preferences] — uncheck if you only want installed package lists backed up"),
                cx,
                {
                    let v = view.clone();
                    move |enabled, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.backup_include_preferences = enabled;
                            app.state.save_settings();
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "backup-gist",
                "Sync backup to a Secret GitHub Gist",
                s.backup_gist_enabled,
                Some("Automatically uploads/updates an unlisted Secret Gist after scheduled backups using the dedicated Backup Gist Token below (never uses your read-only API token)"),
                cx,
                {
                    let v = view.clone();
                    move |enabled, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.backup_gist_enabled = enabled;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Secret GitHub Gist Backup",
                                if enabled { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        });
                    }
                },
            ))
            .child({
                let gist_pat_configured = state.backup_gist_token_configured;
                let v_save_gist = view.clone();
                let v_clear_gist = view.clone();
                div()
                    .p_3()
                    .rounded(px(10.0))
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
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .child(
                                                gpui_kit::component::Icon::new(IconName::Github)
                                                    .small(),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child("Dedicated Backup Gist Token (Least-Privilege `gist` Scope)"),
                                            )
                                            .child(badge_pill(
                                                if gist_pat_configured {
                                                    "Gist Token Saved"
                                                } else {
                                                    "Gist Token Not Set"
                                                },
                                                if gist_pat_configured {
                                                    cx.theme().success
                                                } else {
                                                    cx.theme().muted_foreground
                                                },
                                                if gist_pat_configured {
                                                    cx.theme().success.opacity(0.16)
                                                } else {
                                                    cx.theme().popover
                                                },
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Note: A GitHub Secret Gist is unlisted (hidden from search), NOT encrypted or access-controlled like a private vault — anyone with the URL can view it. This credential is stored separately from your read-only GitHub API quota token and only requires Gist write access."),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(240.0))
                                            .child(Input::new(&app_root.backup_gist_pat_input).small()),
                                    )
                                    .child(
                                        Button::new("bkp-gist-pat-create")
                                            .outline()
                                            .small()
                                            .icon(IconName::ExternalLink)
                                            .label("Create Gist Token")
                                            .tooltip("Open GitHub token creation page with `gist` scope pre-selected")
                                            .on_click(|_, _, cx| {
                                                cx.open_url("https://github.com/settings/tokens/new?scopes=gist&description=Altair%20App%20Store%20Backup");
                                            }),
                                    )
                                    .child(
                                        Button::new("bkp-gist-pat-save")
                                            .primary()
                                            .small()
                                            .icon(IconName::ShieldCheck)
                                            .label(if gist_pat_configured {
                                                "Update Token"
                                            } else {
                                                "Save Gist Token"
                                            })
                                            .on_click(move |_, window, cx| {
                                                v_save_gist.update(cx, |app, cx| {
                                                    app.save_backup_gist_pat(window, cx);
                                                });
                                            }),
                                    )
                                    .when(gist_pat_configured, |row| {
                                        row.child(
                                            Button::new("bkp-gist-pat-clear")
                                                .danger()
                                                .small()
                                                .icon(IconName::Trash)
                                                .label("Remove")
                                                .on_click(move |_, window, cx| {
                                                    v_clear_gist.update(cx, |app, cx| {
                                                        app.clear_backup_gist_pat(window, cx);
                                                    });
                                                }),
                                        )
                                    }),
                            ),
                    )
            })
            .child(render_backup_paths_box(app_root, view.clone(), cx))
            .when(s.backup_last_run_utc.is_none(), |this| {
                let v_b_first = view.clone();
                this.child(
                    EmptyState::new(
                        "bkp-empty-first",
                        IconName::Archive,
                        state.t("empty-backup-title"),
                        state.t("empty-backup-desc"),
                    )
                    .variant(EmptyStateVariant::Compact)
                    .tone(EmptyStateTone::Primary)
                    .reduced_motion(state.effective_reduced_motion())
                    .action(
                        Button::new("bkp-empty-run-now")
                            .primary()
                            .small()
                            .icon(IconName::Download)
                            .loading(state.backing_up_now)
                            .disabled(state.backing_up_now)
                            .label(state.t("empty-backup-cta"))
                            .on_click(move |_, _, cx| {
                                v_b_first.update(cx, |app, cx| {
                                    app.run_backup_now(true, true, cx);
                                });
                            }),
                    )
                    .render(cx),
                )
            })
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .child(badge_pill(
                                &format!("Local: {last_backup_lbl}"),
                                cx.theme().muted_foreground,
                                cx.theme().secondary,
                            ))
                            .child(badge_pill(
                                &if state.backup_gist_token_configured {
                                    "Cloud Gist: Token Ready".to_string()
                                } else {
                                    "Cloud Gist: Local Only".to_string()
                                },
                                if state.backup_gist_token_configured {
                                    cx.theme().success
                                } else {
                                    cx.theme().muted_foreground
                                },
                                if state.backup_gist_token_configured {
                                    cx.theme().success.opacity(0.14)
                                } else {
                                    cx.theme().secondary
                                },
                            ))
                            .when_some(s.backup_gist_id.as_deref(), |row, gid| {
                                let gid_open = gid.to_string();
                                row.child(badge_pill(
                                    &format!("Gist: {gid}"),
                                    cx.theme().accent,
                                    cx.theme().accent.opacity(0.14),
                                ))
                                .child(
                                    Button::new("bkp-open-saved-gist")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::ExternalLink)
                                        .label("Open Gist")
                                        .tooltip("Open your synced GitHub Gist in the browser")
                                        .on_click(move |_, _, cx| {
                                            cx.open_url(&format!("https://gist.github.com/{gid_open}"));
                                        }),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .child(
                                Button::new("bkp-run-now")
                                    .primary()
                                    .small()
                                    .icon(IconName::Download)
                                    .loading(state.backing_up_now)
                                    .disabled(state.backing_up_now)
                                    .label("Backup Now")
                                    .on_click(move |_, _, cx| {
                                        v_b_now.update(cx, |app, cx| {
                                            app.run_backup_now(true, true, cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("bkp-upload-gist")
                                    .outline()
                                    .small()
                                    .icon(IconName::Github)
                                    .loading(state.uploading_backup_gist)
                                    .disabled(state.uploading_backup_gist || state.backing_up_now)
                                    .label("Upload Secret Gist")
                                    .tooltip("Upload or update your Secret GitHub Gist backup using the Dedicated Backup Gist Token above")
                                    .on_click(move |_, _, cx| {
                                        v_b_gist.update(cx, |app, cx| {
                                            app.upload_backup_to_secret_gist(true, cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("bkp-browser-gist")
                                    .outline()
                                    .small()
                                    .icon(IconName::ExternalLink)
                                    .disabled(state.backing_up_now)
                                    .label("Browser Gist")
                                    .tooltip("Copy formatted backup snapshot to clipboard and open gist.github.com (no GitHub PAT required)")
                                    .on_click(move |_, _, cx| {
                                        v_b_browser.update(cx, |app, cx| {
                                            app.copy_and_open_backup_in_browser_gist(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("bkp-open-folder-btn")
                                    .outline()
                                    .small()
                                    .icon(IconName::FolderOpen)
                                    .label("Open Folder")
                                    .tooltip("Open local backups directory in File Explorer")
                                    .on_click(move |_, _, cx| {
                                        v_b_open.update(cx, |app, cx| {
                                            app.open_backup_directory(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("bkp-verify")
                                    .outline()
                                    .small()
                                    .icon(IconName::ShieldCheck)
                                    .disabled(state.backing_up_now)
                                    .label("Verify Backup")
                                    .tooltip("Parse the newest local backup file and verify package & preference counts")
                                    .on_click(move |_, _, cx| {
                                        v_b_verify.update(cx, |app, cx| {
                                            app.verify_latest_local_backup(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("bkp-restore")
                                    .outline()
                                    .small()
                                    .icon(IconName::FolderOpen)
                                    .label("Restore Backup...")
                                    .tooltip("Import an Altair .toml or UniGetUI .ubundle/.json backup")
                                    .on_click(move |_, window, cx| {
                                        v_b_restore.update(cx, |app, cx| {
                                            app.import_pack_file(false, window, cx);
                                        });
                                    }),
                            ),
                    ),
            ),
        cx,
    )
    .into_any_element()
}

#[inline(never)]
fn render_backup_selectors(
    s: &altair_core::AltairSettings,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_3()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .flex_wrap()
                .child(field_label("Schedule", cx))
                .children(
                    [
                        BackupSchedule::OnStartup,
                        BackupSchedule::Daily,
                        BackupSchedule::Every3Days,
                        BackupSchedule::Weekly,
                    ]
                    .into_iter()
                    .map(|sched| {
                        let v = view.clone();
                        filter_chip_with_hint(
                            &format!("bkp-sched-{sched:?}"),
                            sched.display_label(),
                            s.backup_schedule == sched,
                            None,
                            Some("How often scheduled backups run"),
                            cx,
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.backup_schedule = sched;
                                    app.state.save_settings();
                                    app.audit_setting_change(
                                        "Backup Schedule",
                                        sched.display_label(),
                                    );
                                    cx.notify();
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
                .child(field_label("Format", cx))
                .children(
                    [
                        BackupFormat::Toml,
                        BackupFormat::Ubundle,
                        BackupFormat::Both,
                    ]
                    .into_iter()
                    .map(|fmt| {
                        let v = view.clone();
                        filter_chip_with_hint(
                            &format!("bkp-fmt-{fmt:?}"),
                            fmt.display_label(),
                            s.backup_format == fmt,
                            None,
                            Some("Choose Altair native .toml bundle, UniGetUI .ubundle JSON, or both"),
                            cx,
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.backup_format = fmt;
                                    app.state.save_settings();
                                    app.audit_setting_change("Backup Format", fmt.display_label());
                                    cx.notify();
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
                .child(field_label("Keep Copies", cx))
                .children(
                    [
                        (0u16, "Unlimited"),
                        (5, "Keep 5"),
                        (10, "Keep 10"),
                        (20, "Keep 20"),
                        (30, "Keep 30"),
                    ]
                    .into_iter()
                    .map(|(keep, lbl)| {
                        let v = view.clone();
                        filter_chip_with_hint(
                            &format!("bkp-ret-{keep}"),
                            lbl,
                            s.backup_retention_count == keep,
                            None,
                            Some("When timestamped backups exceed this limit, oldest files are pruned after each new backup commits"),
                            cx,
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.backup_retention_count = keep;
                                    app.state.save_settings();
                                    app.audit_setting_change("Backup Retention", lbl);
                                    cx.notify();
                                });
                            },
                        )
                    }),
                ),
        )
        .into_any_element()
}

#[inline(never)]
fn render_backup_paths_box(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let backup_dir_str = altair_core::resolve_backup_dir(s, &state.paths.data_dir)
        .display()
        .to_string();
    let v_b_browse = view.clone();
    let v_b_reset = view.clone();
    let v_b_open = view.clone();
    let v_b_prefix = view;

    v_flex()
        .gap_2()
        .p_3()
        .rounded(px(8.0))
        .bg(cx.theme().secondary)
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(format!("Backup folder: {backup_dir_str}")),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            Button::new("bkp-browse-dir")
                                .outline()
                                .xsmall()
                                .icon(IconName::FolderOpen)
                                .label("Browse...")
                                .on_click(move |_, window, cx| {
                                    v_b_browse.update(cx, |app, cx| {
                                        app.browse_backup_directory(window, cx);
                                    });
                                }),
                        )
                        .when(s.backup_dir.is_some(), |r| {
                            r.child(
                                Button::new("bkp-reset-dir")
                                    .outline()
                                    .xsmall()
                                    .label("Reset Default")
                                    .on_click(move |_, _, cx| {
                                        v_b_reset.update(cx, |app, cx| {
                                            app.clear_backup_directory(cx);
                                        });
                                    }),
                            )
                        })
                        .child(
                            Button::new("bkp-open-dir")
                                .outline()
                                .xsmall()
                                .label("Open Folder")
                                .on_click(move |_, _, cx| {
                                    v_b_open.update(cx, |app, cx| {
                                        app.open_backup_directory(cx);
                                    });
                                }),
                        ),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(field_label("File Prefix", cx))
                .child(
                    div().flex_1().min_w(px(200.0)).child(
                        Input::new(&app_root.backup_prefix_input)
                            .small()
                            .cleanable(true),
                    ),
                )
                .child(
                    Button::new("bkp-save-prefix")
                        .outline()
                        .small()
                        .label("Save Prefix")
                        .on_click(move |_, _, cx| {
                            v_b_prefix.update(cx, |app, cx| {
                                app.save_backup_filename_prefix(cx);
                            });
                        }),
                ),
        )
        .into_any_element()
}
