use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use altair_core::{BackupFormat, BackupSchedule};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{field_label, settings_section, toggle_row};

pub(super) fn render_backup_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    v_flex()
        .gap_4()
        .w_full()
        .child(render_backup_section(app_root, view, cx))
}

#[inline(never)]
fn render_backup_section(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let v_b_now = view.clone();
    let v_b_gist = view.clone();
    let v_b_browser = view.clone();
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
            "Retention policy: When saved backups reach Keep {}, the oldest matching backup file is automatically deleted before creating a new copy.",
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
                Some("Embeds [preferences] into .toml backups so restoring a backup recovers your Altair configuration too"),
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
                Some("Uploads/updates a private Secret Gist automatically when scheduled backups run (requires GitHub PAT with `gist` scope in Packages & Hooks)"),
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
            .child(render_backup_paths_box(app_root, view, cx))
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
                                &last_backup_lbl,
                                cx.theme().muted_foreground,
                                cx.theme().secondary,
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
                                        .ghost()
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
                                    .tooltip("Upload or update your Secret GitHub Gist backup (requires PAT with `gist` scope)")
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
                            Some("When timestamped backups hit this limit, oldest files are removed before creating new backups"),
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
                                    .ghost()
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
