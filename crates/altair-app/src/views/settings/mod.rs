use crate::app::AltairApp;
use crate::components::{badge_pill, dev_build_badge, filter_chip_with_hint, sticky_page};
use crate::state::{SettingsTab, ShortcutAction};
use altair_core::{KeyboardShortcuts, is_debug_build};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

mod appearance;
mod backup;
mod general;
mod logs_shortcuts;
mod updates_packages;

use appearance::render_appearance_tab;
use backup::render_backup_tab;
use general::render_general_tab;
use logs_shortcuts::{render_logs_queue_tab, render_shortcuts_tab};
use updates_packages::{render_packages_hooks_tab, render_updates_guards_tab};

/// Screen 8: Tabbed Settings, Dependencies, Notifications, Queue Cleanup, and Shortcuts.
pub fn render_settings(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> impl IntoElement {
    let state = &app_root.state;
    let active_tab = state.settings_tab;
    let reduced = state.effective_reduced_motion();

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
                        .gap_0p5()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("settings-title")),
                                )
                                .when(is_debug_build(), |b| {
                                    b.child(dev_build_badge("set-dev-badge", cx))
                                }),
                        )
                        .child({
                            let cfg_path = state.paths.config_path().display().to_string();
                            let stored_text = if state.paths.is_portable {
                                state.tf(
                                    "settings-stored-portable",
                                    &[("path", altair_core::FluentValue::from(cfg_path.as_str()))],
                                )
                            } else {
                                state.tf(
                                    "settings-stored-at",
                                    &[("path", altair_core::FluentValue::from(cfg_path.as_str()))],
                                )
                            };
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(stored_text)
                        }),
                )
                .child({
                    let v_wiz = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("set-replay-onboarding")
                                .outline()
                                .xsmall()
                                .icon(IconName::Sparkles)
                                .label(state.t("onboarding-replay"))
                                .on_click(move |_, _, cx| {
                                    v_wiz.update(cx, |app, cx| {
                                        app.state.onboarding_step = 0;
                                        app.state.onboarding_open = true;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(badge_pill(
                            &if is_debug_build() {
                                state.t("settings-profile-debug")
                            } else {
                                state.t("settings-profile-release")
                            },
                            if is_debug_build() {
                                cx.theme().warning
                            } else {
                                cx.theme().accent
                            },
                            if is_debug_build() {
                                cx.theme().warning.opacity(0.16)
                            } else {
                                cx.theme().accent.opacity(0.14)
                            },
                        ))
                }),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .flex_wrap()
                .child(
                    div()
                        .w(px(300.0))
                        .max_w_full()
                        .child(
                            Input::new(&app_root.settings_search_input)
                                .small()
                                .cleanable(true)
                                .prefix(
                                    gpui_kit::component::Icon::new(IconName::Search).small(),
                                ),
                        ),
                )
                .when(!state.settings_search_query.trim().is_empty(), |row| {
                    let q = state.settings_search_query.trim().to_ascii_lowercase();
                    let index: [(&str, &str, SettingsTab); 15] = [
                        ("Notifications & Tray", "toast desktop banner tray startup login", SettingsTab::General),
                        ("Language & Region", "locale fluent language translation", SettingsTab::General),
                        ("Theme & Accent", "dark light accent color backdrop font density", SettingsTab::Appearance),
                        ("Update Schedule & Edge", "auto update schedule edge quiet hours battery metered", SettingsTab::UpdatesGuards),
                        ("Package Sources", "winget scoop chocolatey msstore npm pipx uv cargo dotnet bun pip vcpkg github pat token", SettingsTab::PackagesHooks),
                        ("Install Defaults", "scope arch portable shortcut interactive hash clean uninstall parallel", SettingsTab::PackagesHooks),
                        ("Drives, Custom Folders & Locations", "drive disk folder path custom location preserve lock backup portable duplicate c d e usb", SettingsTab::PackagesHooks),
                        ("Cache & Storage", "cache limit clear disk usage", SettingsTab::PackagesHooks),
                        ("Proxy & Catalog URL", "proxy http socks5 catalog sync official custom", SettingsTab::PackagesHooks),
                        ("PowerShell Hooks", "hooks pre post pwsh powershell7 timeout abort env", SettingsTab::PackagesHooks),
                        ("Runtime Paths & Repair", "repair winget pins dependencies git path", SettingsTab::PackagesHooks),
                        ("Activity Logs & Queue", "logs retention audit queue auto clear terminal", SettingsTab::LogsQueue),
                        ("Backups & Gist Sync", "backup schedule toml ubundle gist export import", SettingsTab::Backup),
                        ("Keyboard Shortcuts", "shortcut hotkey keybind ctrl", SettingsTab::Shortcuts),
                        ("Self-Update", "altair self update channel", SettingsTab::UpdatesGuards),
                    ];
                    let hits: Vec<(&str, SettingsTab)> = index
                        .into_iter()
                        .filter(|(label, keywords, tab)| {
                            label.to_ascii_lowercase().contains(&q)
                                || keywords.contains(&q)
                                || format!("{tab:?}").to_ascii_lowercase().contains(&q)
                        })
                        .map(|(label, _, tab)| (label, tab))
                        .collect();
                    if hits.is_empty() {
                        row.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("No matching settings sections"),
                        )
                    } else {
                        row.children(hits.into_iter().map(|(label, tab)| {
                            let v_jump = view.clone();
                            Button::new(SharedString::from(format!("set-hit-{label}")))
                                .outline()
                                .xsmall()
                                .label(label)
                                .on_click(move |_, _, cx| {
                                    v_jump.update(cx, |app, cx| {
                                        app.state.settings_tab = tab;
                                        if tab == SettingsTab::PackagesHooks
                                            && label == "Runtime Paths & Repair"
                                        {
                                            app.state.show_all_runtime_paths = true;
                                        }
                                        cx.notify();
                                    });
                                })
                        }))
                    }
                }),
        )
        .child(
            h_flex()
                .gap_1p5()
                .flex_wrap()
                .children(SettingsTab::all().into_iter().map(|tab| {
                    let v = view.clone();
                    let icon = match tab {
                        SettingsTab::General => IconName::Bell,
                        SettingsTab::Appearance => IconName::Sparkles,
                        SettingsTab::UpdatesGuards => IconName::ShieldCheck,
                        SettingsTab::PackagesHooks => IconName::Package,
                        SettingsTab::LogsQueue => IconName::ScrollText,
                        SettingsTab::Backup => IconName::HardDrive,
                        SettingsTab::Shortcuts => IconName::Terminal,
                    };
                    let tab_label = match tab {
                        SettingsTab::General => state.t("settings-tab-general"),
                        SettingsTab::Appearance => state.t("settings-tab-appearance"),
                        SettingsTab::UpdatesGuards => state.t("settings-tab-updates"),
                        SettingsTab::PackagesHooks => state.t("settings-tab-packages"),
                        SettingsTab::LogsQueue => state.t("settings-tab-logs"),
                        SettingsTab::Backup => state.t("settings-tab-backup"),
                        SettingsTab::Shortcuts => state.t("settings-tab-shortcuts"),
                    };
                    filter_chip_with_hint(
                        &format!("set-tab-{tab:?}"),
                        &tab_label,
                        active_tab == tab,
                        Some(icon),
                        Some(tab.hint()),
                        cx,
                        move |_, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings_tab = tab;
                                cx.notify();
                            });
                        },
                    )
                })),
        );

    let tab_body = v_flex()
        .gap_4()
        .w_full()
        .when_some(state.settings_recovery_warning.clone(), |this, warn| {
            this.child(
                h_flex()
                    .w_full()
                    .p_3()
                    .gap_2()
                    .items_center()
                    .rounded(px(10.0))
                    .bg(cx.theme().warning.opacity(0.12))
                    .border_1()
                    .border_color(cx.theme().warning.opacity(0.4))
                    .child(
                        gpui_kit::component::Icon::new(IconName::TriangleAlert)
                            .small()
                            .text_color(cx.theme().warning),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(warn),
                    ),
            )
        })
        .child(match active_tab {
            SettingsTab::General => render_general_tab(app_root, view, cx),
            SettingsTab::Appearance => render_appearance_tab(app_root, view, cx),
            SettingsTab::UpdatesGuards => render_updates_guards_tab(app_root, view, cx),
            SettingsTab::PackagesHooks => render_packages_hooks_tab(app_root, view, cx),
            SettingsTab::LogsQueue => render_logs_queue_tab(app_root, view, cx),
            SettingsTab::Backup => render_backup_tab(app_root, view, cx),
            SettingsTab::Shortcuts => render_shortcuts_tab(app_root, view, cx),
        });

    sticky_page("scroll-settings", reduced, header, tab_body, cx)
}

pub(super) fn field_label(label: &str, cx: &App) -> Div {
    div()
        .text_xs()
        .w(px(140.0))
        .text_color(cx.theme().muted_foreground)
        .child(label.to_string())
}

pub(super) fn shortcut_row(
    label: &str,
    action: ShortcutAction,
    binding: &str,
    capturing: Option<ShortcutAction>,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let is_capturing = capturing == Some(action);
    h_flex()
        .justify_between()
        .items_center()
        .py_1()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().foreground)
                .child(label.to_string()),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(badge_pill(
                    &if is_capturing {
                        "Press keys... (Esc cancel)".to_string()
                    } else {
                        KeyboardShortcuts::format_display(binding)
                    },
                    if is_capturing {
                        cx.theme().primary
                    } else {
                        cx.theme().foreground
                    },
                    cx.theme().secondary,
                ))
                .child(
                    Button::new(SharedString::from(format!("sc-rebind-{action:?}")))
                        .outline()
                        .xsmall()
                        .label(if is_capturing { "Cancel" } else { "Rebind" })
                        .tooltip("Click and press a new key combination")
                        .on_click(move |_, _, cx| {
                            view.update(cx, |app, cx| {
                                app.state.capturing_shortcut =
                                    if is_capturing { None } else { Some(action) };
                                cx.notify();
                            });
                        }),
                ),
        )
}

pub(super) fn settings_section(title: &str, body: impl IntoElement, cx: &App) -> Div {
    div()
        .p_5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .gap_3p5()
                .child(
                    div()
                        .pb_2p5()
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.65))
                        .text_base()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(title.to_string()),
                )
                .child(body),
        )
}

pub(super) fn toggle_row(
    id: &str,
    label: &str,
    checked: bool,
    hint: Option<&str>,
    cx: &App,
    on_change: impl Fn(bool, &mut App) + 'static,
) -> Stateful<Div> {
    let hint_owned = hint.map(SharedString::from);
    let hint_line = hint.map(str::to_string);
    h_flex()
        .id(SharedString::from(format!("row-{id}")))
        .justify_between()
        .items_center()
        .gap_4()
        .px_2p5()
        .py_2()
        .rounded(px(8.0))
        .hover(|s| s.bg(cx.theme().secondary.opacity(0.45)))
        .when_some(hint_owned, |this, text| {
            this.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        })
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(cx.theme().foreground)
                        .child(label.to_string()),
                )
                .when_some(hint_line, |col, text| {
                    col.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(text),
                    )
                }),
        )
        .child(
            Switch::new(SharedString::from(id.to_string()))
                .checked(checked)
                .on_change(move |val, _, cx| on_change(*val, cx)),
        )
}
