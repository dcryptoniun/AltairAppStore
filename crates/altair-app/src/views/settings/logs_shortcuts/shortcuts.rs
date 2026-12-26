use crate::app::AltairApp;
use crate::app::chrome::format_overlay_hold_key;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::state::ShortcutAction;
use crate::toasts::ToastLevel;
use altair_core::KeyboardShortcuts;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

use super::super::{field_label, settings_section, shortcut_row};

pub(in crate::views::settings) fn render_shortcuts_tab(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let current_hold = s.shortcut_overlay_key.trim().to_ascii_lowercase();
    let capturing_hold = state.capturing_shortcut == Some(ShortcutAction::OverlayHoldKey);
    let hold_display = if capturing_hold {
        state.t("settings-shortcut-overlay-press")
    } else {
        format_overlay_hold_key(&s.shortcut_overlay_key)
    };
    let v_hold_cap = view.clone();

    v_flex()
        .gap_4()
        .w_full()
        .child(settings_section(
            &state.t("settings-shortcut-overlay-section"),
            v_flex()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("settings-shortcut-overlay-desc")),
                )
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(field_label(&state.t("settings-shortcut-overlay-key"), cx))
                                .children(
                                    [
                                        ("ctrl", "Ctrl (Default)"),
                                        ("alt", "Alt"),
                                        ("shift", "Shift"),
                                        ("always", "Always"),
                                        ("off", "Off"),
                                    ]
                                    .into_iter()
                                    .map(|(val, lbl)| {
                                        let v = view.clone();
                                        let active = current_hold == val
                                            || (val == "ctrl"
                                                && (current_hold.is_empty()
                                                    || current_hold == "control"));
                                        filter_chip_with_hint(
                                            &format!("sc-hold-{val}"),
                                            lbl,
                                            active,
                                            None,
                                            Some("Choose which key reveals all shortcuts directly on the UI"),
                                            cx,
                                            move |_, cx| {
                                                let chosen = val.to_string();
                                                v.update(cx, |app, cx| {
                                                    app.state.settings.shortcut_overlay_key =
                                                        chosen;
                                                    app.state.shortcut_overlay_active = false;
                                                    app.state.capturing_shortcut = None;
                                                    app.state.save_settings();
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
                                .child(badge_pill(
                                    &hold_display,
                                    if capturing_hold {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().foreground
                                    },
                                    cx.theme().secondary,
                                ))
                                .child(
                                    Button::new("sc-hold-custom")
                                        .outline()
                                        .xsmall()
                                        .label(if capturing_hold {
                                            state.t("common-cancel")
                                        } else {
                                            state.t("settings-shortcut-overlay-custom")
                                        })
                                        .tooltip("Click and press any key (including Ctrl, Alt, Shift, or F1) to use as the hold trigger")
                                        .on_click(move |_, _, cx| {
                                            v_hold_cap.update(cx, |app, cx| {
                                                app.state.capturing_shortcut = if capturing_hold {
                                                    None
                                                } else {
                                                    Some(ShortcutAction::OverlayHoldKey)
                                                };
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                ),
            cx,
        ))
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
                .child(shortcut_row(
                    &state.t("settings-shortcut-back"),
                    ShortcutAction::NavigateBack,
                    &s.shortcuts.navigate_back,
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
                            .tooltip("Restore default Ctrl+K, Ctrl+B, Ctrl+R, Ctrl+F, and Alt+Left bindings")
                            .on_click(move |_, _, cx| {
                                v_reset.update(cx, |app, cx| {
                                    app.state.settings.shortcuts = KeyboardShortcuts::default();
                                    app.state.settings.shortcut_overlay_key = "ctrl".to_string();
                                    app.state.shortcut_overlay_active = false;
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
            &state.t("settings-nav-shortcuts-section"),
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("settings-nav-shortcuts-desc")),
                )
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap_2()
                        .children(
                            [
                                ("Ctrl+1", state.t("nav-discover")),
                                ("Ctrl+2", state.t("nav-browse")),
                                ("Ctrl+3", state.t("nav-packs")),
                                ("Ctrl+4", state.t("nav-library")),
                                ("Ctrl+5", state.t("nav-startup")),
                                ("Ctrl+6", state.t("nav-updates")),
                                ("Ctrl+7", state.t("nav-queue")),
                                ("Ctrl+8", state.t("nav-settings")),
                                ("Ctrl+9", state.t("nav-support")),
                                ("Ctrl+0", state.t("nav-about")),
                                ("Ctrl+L", state.t("sc-hud-logs")),
                                ("Alt+Left / Esc", state.t("sc-hud-back")),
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
            "cli-list",
            "List Installed Apps",
            "altair list --updates --json",
            "Inspect installed apps filtered by updates/source with optional JSON output",
        ),
        (
            "cli-favorites",
            "Favorites & Export",
            "altair favorites --export favorites.toml",
            "Print starred favorites or export them to a reusable TOML file",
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
