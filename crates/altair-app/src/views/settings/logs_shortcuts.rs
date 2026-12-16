use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::state::{Screen, ShortcutAction};
use crate::toasts::ToastLevel;
use altair_core::{KeyboardShortcuts, QueueAutoClearScope};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

use super::{field_label, settings_section, shortcut_row, toggle_row};

pub(super) fn render_logs_queue_tab(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let v_open_logs = view.clone();
    let v_exp_logs = view.clone();
    let v_clr_logs = view.clone();
    let v_clr_q = view.clone();
    let v_diag_cp = view.clone();
    let logs_dir = state.paths.logs_dir();
    let diag_text = state.build_diagnostic_summary();

    v_flex()
        .gap_4()
        .w_full()
        .child(
            div()
                .p_3p5()
                .rounded(px(10.0))
                .bg(cx.theme().primary.opacity(0.08))
                .border_1()
                .border_color(cx.theme().primary.opacity(0.35))
                .child(
                    h_flex()
                        .gap_3()
                        .items_start()
                        .child(
                            Icon::new(IconName::ShieldCheck)
                                .small()
                                .text_color(cx.theme().primary),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child("100% Local Privacy & Issue Reporting"),
                                        )
                                        .child(badge_pill(
                                            "On-Device Only",
                                            cx.theme().success,
                                            cx.theme().success.opacity(0.16),
                                        )),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("All Activity Logs, Queue output, and Local Diagnostics stay strictly on your PC and are never sent anywhere automatically. Auto-pruning on a day interval (default: 15 days for Activity Logs, 14 days for Diagnostics) keeps disk usage small while preserving multi-day context. If you open a GitHub issue for a bug or error, copying Diagnostics or attaching a local log file helps pinpoint the exact cause fast."),
                                ),
                        ),
                ),
        )
        .child(settings_section(
            &state.t("settings-queue-section"),
            v_flex()
                .gap_3()
                .child(toggle_row(
                    "q-always-show-term",
                    &state.t("settings-always-show-terminal"),
                    s.always_show_queue_terminal,
                    Some("On by default. Keeps the bottom Terminal Output drawer open whenever viewing Activity Queue."),
                    cx,
                    {
                        let v = view.clone();
                        move |enabled, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.always_show_queue_terminal = enabled;
                                app.state.terminal_drawer_open = enabled;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Always Show Queue Terminal",
                                    if enabled { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("settings-queue-autoremove-desc")),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-auto-remove-label"), cx))
                        .children(
                            [
                                (0u32, "Off (Manual)"),
                                (5, "5 min"),
                                (15, "15 min"),
                                (30, "30 min"),
                                (60, "1 hour"),
                                (1440, "24 hours"),
                            ]
                            .into_iter()
                            .map(|(mins, lbl)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("q-autoclr-{mins}"),
                                    lbl,
                                    s.queue_auto_clear_minutes == mins,
                                    None,
                                    Some("Prune finished Activity Queue entries once older than this duration"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.queue_auto_clear_minutes = mins;
                                            app.state.save_settings();
                                            app.audit_setting_change("Queue Auto-Remove Interval", lbl);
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
                        .child(field_label(&state.t("settings-removal-scope-label"), cx))
                        .children(
                            [
                                QueueAutoClearScope::CompletedOnly,
                                QueueAutoClearScope::AllFinished,
                            ]
                            .into_iter()
                            .map(|scope| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("q-clrscope-{scope:?}"),
                                    scope.display_label(),
                                    s.queue_auto_clear_scope == scope,
                                    None,
                                    Some("Choose whether failed/cancelled queue entries are also auto-pruned"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.queue_auto_clear_scope = scope;
                                            app.state.save_settings();
                                            app.audit_setting_change(
                                                "Queue Auto-Remove Scope",
                                                scope.display_label(),
                                            );
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        )
                        .child(
                            Button::new("set-q-clear-now")
                                .outline()
                                .small()
                                .icon(IconName::Trash)
                                .label(state.t("settings-btn-clear-queue-now"))
                                .tooltip("Immediately remove all finished entries from Activity Queue")
                                .on_click(move |_, _, cx| {
                                    v_clr_q.update(cx, |app, cx| {
                                        app.state.queue.retain(|t| t.status.is_active());
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
            cx,
        ))
        .child(settings_section(
            &state.t("settings-audit-section"),
            v_flex()
                .gap_3()
                .child({
                    let audit_path = state.paths.audit_log_path().display().to_string();
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.tf(
                            "settings-audit-summary",
                            &[
                                (
                                    "count",
                                    altair_core::FluentValue::from(state.audit_logs.len() as i64),
                                ),
                                ("path", altair_core::FluentValue::from(audit_path.as_str())),
                            ],
                        ))
                })
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-audit-retention-label"), cx))
                        .children(
                            [
                                (0u16, "Manual (Keep)"),
                                (3, "3 days"),
                                (7, "7 days"),
                                (15, "15 days"),
                                (30, "30 days"),
                            ]
                            .into_iter()
                            .map(|(days, lbl)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("audit-ret-{days}"),
                                    lbl,
                                    s.audit_log_retention_days == days,
                                    None,
                                    Some("Automatically prune persistent Activity Logs older than this many days (default: 15 days)"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.set_audit_log_retention_days(days, cx);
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
                        .child(field_label("Diagnostic Logs:", cx))
                        .children(
                            [
                                (0u16, "Manual (Keep)"),
                                (7, "7 days"),
                                (14, "14 days (Recommended)"),
                                (30, "30 days"),
                            ]
                            .into_iter()
                            .map(|(days, lbl)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("diag-ret-{days}"),
                                    lbl,
                                    s.diagnostic_log_retention_days == days,
                                    None,
                                    Some("Rotate & auto-prune local altair-diag-YYYY-MM-DD.log files older than this many days (14 days recommended)"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.set_diagnostic_log_retention_days(days, cx);
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("set-open-logs")
                                .primary()
                                .small()
                                .icon(IconName::ScrollText)
                                .label(state.t("settings-btn-open-logs-page"))
                                .tooltip("Browse, filter, and search recorded application & package history")
                                .on_click(move |_, _, cx| {
                                    v_open_logs.update(cx, |app, cx| {
                                        app.navigate(Screen::Logs, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("set-export-logs")
                                .outline()
                                .small()
                                .icon(IconName::Download)
                                .label(state.t("settings-btn-export-audit"))
                                .tooltip("Save audit log history to a .txt or .jsonl file")
                                .on_click(move |_, window, cx| {
                                    v_exp_logs.update(cx, |app, cx| app.export_audit_logs(window, cx));
                                }),
                        )
                        .child(
                            Button::new("set-copy-diag")
                                .outline()
                                .small()
                                .icon(IconName::Copy)
                                .label("Copy Diagnostics")
                                .tooltip("Copy Altair version, PM status, and recent errors to paste into a GitHub issue")
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        diag_text.clone(),
                                    ));
                                    v_diag_cp.update(cx, |app, cx| {
                                        app.push_toast(
                                            None,
                                            "Copied local diagnostic summary to clipboard",
                                            Some(ToastLevel::Success),
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .child(
                            Button::new("set-open-logs-dir")
                                .outline()
                                .small()
                                .icon(IconName::FolderOpen)
                                .label("Open Logs Folder")
                                .tooltip("Open local logs directory containing audit.jsonl and altair-diag-*.log files")
                                .on_click(move |_, _, cx| {
                                    let _ = std::fs::create_dir_all(&logs_dir);
                                    cx.open_with_system(&logs_dir);
                                }),
                        )
                        .child(
                            Button::new("set-clear-logs")
                                .danger()
                                .outline()
                                .small()
                                .icon(IconName::Trash)
                                .label(state.t("settings-btn-clear-audit"))
                                .tooltip("Erase stored audit history from disk")
                                .on_click(move |_, _, cx| {
                                    v_clr_logs.update(cx, |app, cx| app.clear_audit_logs(cx));
                                }),
                        ),
                ),
            cx,
        ))
}

pub(super) fn render_shortcuts_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let s = &state.settings;

    v_flex()
        .gap_4()
        .w_full()
        .child(settings_section(
            &state.t("settings-shortcuts-section"),
            v_flex()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("settings-shortcuts-hint")),
                )
                .child(shortcut_row(
                    &state.t("settings-shortcut-sidebar"),
                    ShortcutAction::ToggleSidebar,
                    &s.shortcuts.toggle_sidebar,
                    state.capturing_shortcut,
                    view.clone(),
                    cx,
                ))
                .child(shortcut_row(
                    &state.t("settings-shortcut-refresh"),
                    ShortcutAction::Refresh,
                    &s.shortcuts.refresh,
                    state.capturing_shortcut,
                    view.clone(),
                    cx,
                ))
                .child(shortcut_row(
                    &state.t("settings-shortcut-palette"),
                    ShortcutAction::CommandPalette,
                    &s.shortcuts.command_palette,
                    state.capturing_shortcut,
                    view.clone(),
                    cx,
                ))
                .child(shortcut_row(
                    &state.t("settings-shortcut-search"),
                    ShortcutAction::FocusSearch,
                    &s.shortcuts.focus_search,
                    state.capturing_shortcut,
                    view.clone(),
                    cx,
                ))
                .child({
                    let v_reset = view.clone();
                    h_flex().justify_end().child(
                        Button::new("sc-reset")
                            .outline()
                            .small()
                            .label(state.t("settings-btn-reset-shortcuts"))
                            .tooltip("Restore default Ctrl+K, Ctrl+B, Ctrl+R, and Ctrl+F bindings")
                            .on_click(move |_, _, cx| {
                                v_reset.update(cx, |app, cx| {
                                    app.state.settings.shortcuts = KeyboardShortcuts::default();
                                    app.state.capturing_shortcut = None;
                                    app.state.save_settings();
                                    app.audit_setting_change(
                                        "Keyboard Shortcuts",
                                        "Reset to Defaults",
                                    );
                                    cx.notify();
                                });
                            }),
                    )
                }),
            cx,
        ))
        .child(settings_section(
            "Screen Navigation Shortcuts",
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Built-in screen shortcuts follow your left sidebar order cleanly (hidden from sidebar labels to keep navigation clutter-free):"),
                )
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap_2()
                        .children(
                            [
                                ("Ctrl+1", "Discover"),
                                ("Ctrl+2", "Browse Catalog"),
                                ("Ctrl+3", "Starter Packs"),
                                ("Ctrl+4", "Installed Library"),
                                ("Ctrl+5", "Startup Apps"),
                                ("Ctrl+6", "Updates"),
                                ("Ctrl+7", "Activity Queue"),
                                ("Ctrl+8", "Settings"),
                                ("Ctrl+9", "Support & Diagnostics"),
                                ("Ctrl+0", "About Altair"),
                                ("Ctrl+L", "Persistent Activity Logs"),
                                ("Esc", "Go Back / Close Command Palette"),
                            ]
                            .into_iter()
                            .map(|(keys, desc)| {
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded(px(6.0))
                                    .bg(cx.theme().secondary.opacity(0.65))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child(desc),
                                    )
                                    .child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded(px(4.0))
                                            .bg(cx.theme().background)
                                            .border_1()
                                            .border_color(cx.theme().border)
                                            .text_xs()
                                            .font_medium()
                                            .text_color(cx.theme().foreground)
                                            .child(keys),
                                    )
                            }),
                        ),
                ),
            cx,
        ))
        .child(settings_section(
            &state.t("settings-cli-section"),
            render_headless_cli_card(app_root, view, cx),
            cx,
        ))
}

fn render_headless_cli_card(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let on_path = state.cli_on_windows_path;
    let dir_label = if state.cli_install_dir.is_empty() {
        "Resolving executable directory...".to_string()
    } else {
        state.cli_install_dir.clone()
    };
    let v_path = view.clone();
    let v_recheck = view.clone();

    let examples = [
        (
            "cli-ui",
            "Launch GUI Window",
            "altair ui",
            "Open or focus the Altair App Store desktop window from terminal (alias: altair launch)",
        ),
        (
            "cli-check",
            "Check Updates",
            "altair check",
            "List pending WinGet updates synchronously respecting pinned & ignored lists",
        ),
        (
            "cli-sync",
            "Sync Remote Catalog",
            "altair sync",
            "Fetch latest SHA-256 verified catalog.sqlite.zst from dcryptoniun/altair-catalog",
        ),
        (
            "cli-update",
            "Update All",
            "altair update --all",
            "Install pending WinGet updates headlessly from PowerShell or scripts",
        ),
        (
            "cli-export-json",
            "Export WinGet JSON",
            "altair export --format winget-json --out apps.json",
            "Generate native winget import JSON snapshot of installed packages",
        ),
        (
            "cli-export-ps1",
            "Export .ps1 Script",
            "altair export --format ps1 --out setup.ps1",
            "Generate a standalone PowerShell bootstrap installer script",
        ),
    ];

    v_flex()
        .gap_3()
        .w_full()
        .child(
            div()
                .p_3()
                .rounded(px(8.0))
                .bg(cx.theme().secondary)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child("Windows Terminal PATH Registration"),
                                        )
                                        .child(if on_path {
                                            badge_pill(
                                                "Registered on PATH",
                                                cx.theme().primary_foreground,
                                                cx.theme().success,
                                            )
                                        } else {
                                            badge_pill(
                                                "Not on PATH",
                                                cx.theme().primary_foreground,
                                                cx.theme().warning,
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "Folder: {dir_label} — Open a new PowerShell or CMD window after adding to PATH."
                                        )),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("cli-path-recheck")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::RefreshCw)
                                        .tooltip("Re-check Windows PATH registry")
                                        .on_click(move |_, _, cx| {
                                            v_recheck.update(cx, |app, cx| {
                                                app.refresh_cli_path_status(cx);
                                            });
                                        }),
                                )
                                .child(if on_path {
                                    Button::new("cli-path-toggle")
                                        .outline()
                                        .xsmall()
                                        .label(state.t("settings-btn-remove-path"))
                                        .tooltip("Remove Altair's folder from HKCU\\Environment\\Path")
                                        .on_click(move |_, _, cx| {
                                            v_path.update(cx, |app, cx| {
                                                app.toggle_cli_windows_path(cx);
                                            });
                                        })
                                } else {
                                    Button::new("cli-path-toggle")
                                        .primary()
                                        .xsmall()
                                        .label(state.t("settings-btn-add-path"))
                                        .tooltip("Register Altair's folder in HKCU\\Environment\\Path so `altair check`, `altair ui`, etc. work from any terminal")
                                        .on_click(move |_, _, cx| {
                                            v_path.update(cx, |app, cx| {
                                                app.toggle_cli_windows_path(cx);
                                            });
                                        })
                                }),
                        ),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Run `altair <command>` in PowerShell / CMD via `altair.com` for synchronous output and reliable `$LASTEXITCODE` (`0` Ok, `1` Failed, `2` Invalid Args, `3` Unavailable/Unsupported, `4` Partial Failure)."),
        )
        .children(examples.into_iter().map(|(id, title, cmd, desc)| {
            let v_copy = view.clone();
            let cmd_str = cmd.to_string();
            div()
                .px_3()
                .py_2()
                .rounded(px(8.0))
                .bg(cx.theme().secondary)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py_0p5()
                                                .rounded(px(5.0))
                                                .bg(cx.theme().popover)
                                                .text_xs()
                                                .text_color(cx.theme().primary)
                                                .child(cmd),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(desc),
                                ),
                        )
                        .child(
                            Button::new(id)
                                .outline()
                                .xsmall()
                                .icon(IconName::Copy)
                                .label(state.t("settings-btn-copy"))
                                .tooltip("Copy CLI command to clipboard")
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        cmd_str.clone(),
                                    ));
                                    let copied_cmd = cmd_str.clone();
                                    v_copy.update(cx, |app, cx| {
                                        app.push_toast(
                                            None,
                                            format!("Copied `{copied_cmd}` to clipboard"),
                                            Some(ToastLevel::Success),
                                            cx,
                                        );
                                    });
                                }),
                        ),
                )
        }))
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("GUI & scheduler flags (`altair.exe`): `--background-check` (Task Scheduler pass), `--minimized` (tray boot), `--open-window`, `--open-uri altair://updates`."),
        )
}
