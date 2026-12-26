use super::AltairApp;
use crate::state::Screen;
use crate::toasts::ToastLevel;
use altair_core::AltairSettings;
use altair_pm::{PackageManagerKind, PackageManagerStatus};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MissingDepAction {
    InstallPm(PackageManagerKind),
    OpenAppFolder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MissingDependencyNotice {
    pub(super) id: &'static str,
    pub(super) message: String,
    pub(super) critical: bool,
    pub(super) dismissible: bool,
    pub(super) action: Option<MissingDepAction>,
    pub(super) action_label: Option<&'static str>,
    pub(super) action_tooltip: Option<&'static str>,
    pub(super) installing: bool,
    pub(super) show_view_deps: bool,
}

/// Computes actionable missing-dependency banners for required or explicitly enabled runtimes.
/// Pure function so every branch is unit-tested cross-platform.
pub(super) fn compute_missing_dependencies(
    settings: &AltairSettings,
    pm_dependencies: &[PackageManagerStatus],
    installing_pm_dep: Option<PackageManagerKind>,
    dismissed: &HashSet<String>,
    elevator_missing: bool,
) -> Vec<MissingDependencyNotice> {
    let mut out = Vec::new();
    let find_dep = |kind: PackageManagerKind| pm_dependencies.iter().find(|d| d.kind == kind);

    if elevator_missing && !dismissed.contains("elevator") {
        out.push(MissingDependencyNotice {
            id: "elevator",
            message: "Helper binary 'altair-elevator.exe' was not found beside Altair — elevated installs, updates, uninstalls, startup edits, and debloater changes require it. Re-extract the full portable ZIP or check antivirus quarantine.".to_string(),
            critical: true,
            dismissible: true,
            action: Some(MissingDepAction::OpenAppFolder),
            action_label: Some("Open App Folder"),
            action_tooltip: Some("Open the folder containing altair.exe to verify altair-elevator.exe is present"),
            installing: false,
            show_view_deps: false,
        });
    }

    if (settings.enable_winget || settings.enable_msstore)
        && find_dep(PackageManagerKind::Winget).is_some_and(|d| !d.installed)
    {
        out.push(MissingDependencyNotice {
            id: "winget",
            message: "WinGet (Microsoft App Installer) was not found on this system — installs and updates for WinGet and Microsoft Store require WinGet.".to_string(),
            critical: true,
            dismissible: false,
            action: Some(MissingDepAction::InstallPm(PackageManagerKind::Winget)),
            action_label: Some("Install WinGet"),
            action_tooltip: Some("Download and install Microsoft App Installer (WinGet)"),
            installing: installing_pm_dep == Some(PackageManagerKind::Winget),
            show_view_deps: true,
        });
    }

    if settings.enable_scoop
        && find_dep(PackageManagerKind::Scoop).is_some_and(|d| d.installed)
        && find_dep(PackageManagerKind::Git).is_some_and(|d| !d.installed)
        && !dismissed.contains("git")
    {
        out.push(MissingDependencyNotice {
            id: "git",
            message: "Git is not installed — Scoop is enabled and needs Git to add buckets and pull package updates.".to_string(),
            critical: false,
            dismissible: true,
            action: Some(MissingDepAction::InstallPm(PackageManagerKind::Git)),
            action_label: Some("Install Git"),
            action_tooltip: Some("Install Git for Windows so Scoop bucket updates work"),
            installing: installing_pm_dep == Some(PackageManagerKind::Git),
            show_view_deps: true,
        });
    }

    if settings.enable_chocolatey
        && find_dep(PackageManagerKind::Chocolatey).is_some_and(|d| !d.installed)
        && !dismissed.contains("choco")
    {
        out.push(MissingDependencyNotice {
            id: "choco",
            message:
                "Chocolatey is enabled in Settings, but choco.exe was not found on this system."
                    .to_string(),
            critical: false,
            dismissible: true,
            action: Some(MissingDepAction::InstallPm(PackageManagerKind::Chocolatey)),
            action_label: Some("Install Chocolatey"),
            action_tooltip: Some("Install Chocolatey package manager or disable it in Settings"),
            installing: installing_pm_dep == Some(PackageManagerKind::Chocolatey),
            show_view_deps: true,
        });
    }

    out
}

/// Displays a native modal error dialog when startup fails before the GPUI window opens.
#[cfg(windows)]
pub(super) fn show_fatal_startup_error(message: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::PCWSTR;

    let title_w: Vec<u16> = "Altair App Store — Startup Error"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let msg_w: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Both UTF-16 buffers are NUL-terminated and live for the duration of MessageBoxW.
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(msg_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
pub(super) fn show_fatal_startup_error(message: &str) {
    eprintln!("Altair App Store — Startup Error:\n{message}");
}

impl AltairApp {
    pub(super) fn render_settings_save_error_banner(
        &self,
        view: &Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        let err = self.state.last_settings_save_error()?;
        let v_copy = view.clone();
        let v_dismiss = view.clone();
        let err_for_copy = err.clone();
        let accent = cx.theme().danger;

        Some(
            h_flex()
                .flex_shrink_0()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .px_4()
                .py_2p5()
                .rounded(px(10.0))
                .bg(accent.opacity(0.14))
                .border_1()
                .border_color(accent.opacity(0.45))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .items_center()
                        .child(
                            Icon::new(IconName::TriangleAlert)
                                .small()
                                .text_color(accent),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(err),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("settings-save-err-copy")
                                .outline()
                                .xsmall()
                                .icon(IconName::Copy)
                                .label("Copy Error")
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        err_for_copy.clone(),
                                    ));
                                    v_copy.update(cx, |app, cx| {
                                        app.push_toast(
                                            None,
                                            "Copied settings save error to clipboard.".to_string(),
                                            Some(ToastLevel::Info),
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .child(
                            Button::new("settings-save-err-dismiss")
                                .ghost()
                                .xsmall()
                                .icon(IconName::X)
                                .tooltip("Dismiss warning")
                                .on_click(move |_, _, cx| {
                                    v_dismiss.update(cx, |app, cx| {
                                        app.state.clear_settings_save_error();
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_missing_dependency_banners(
        &self,
        view: &Entity<Self>,
        cx: &App,
    ) -> Vec<AnyElement> {
        #[cfg(windows)]
        let elevator_missing =
            !altair_pm::is_running_elevated() && altair_pm::find_elevator_executable().is_none();
        #[cfg(not(windows))]
        let elevator_missing = false;

        let notices = compute_missing_dependencies(
            &self.state.settings,
            &self.state.pm_dependencies,
            self.state.installing_pm_dep,
            &self.state.dismissed_dep_banners,
            elevator_missing,
        );

        notices
            .into_iter()
            .map(|notice| {
                let accent = if notice.critical {
                    cx.theme().danger
                } else {
                    cx.theme().warning
                };
                let notice_id = notice.id;
                let v_open_deps = view.clone();
                let v_action = view.clone();
                let v_dismiss = view.clone();
                let show_view_deps = notice.show_view_deps;
                let dismissible = notice.dismissible;
                let installing = notice.installing;
                let action = notice.action.clone();
                let action_label = notice.action_label;
                let action_tooltip = notice.action_tooltip;

                h_flex()
                    .flex_shrink_0()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .px_4()
                    .py_2p5()
                    .rounded(px(10.0))
                    .bg(accent.opacity(0.14))
                    .border_1()
                    .border_color(accent.opacity(0.45))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .items_center()
                            .child(
                                Icon::new(if notice.critical {
                                    IconName::TriangleAlert
                                } else {
                                    IconName::Info
                                })
                                .small()
                                .text_color(accent),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(notice.message),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .when(show_view_deps, |row| {
                                row.child(
                                    Button::new(SharedString::from(format!(
                                        "dep-open-settings-{notice_id}"
                                    )))
                                    .outline()
                                    .xsmall()
                                    .label("View Dependencies")
                                    .tooltip("Open Settings → Packages & Dependencies")
                                    .on_click(
                                        move |_, _, cx| {
                                            v_open_deps.update(cx, |app, cx| {
                                                app.state.settings_tab =
                                                    crate::state::SettingsTab::PackagesHooks;
                                                app.navigate(Screen::Settings, cx);
                                            });
                                        },
                                    ),
                                )
                            })
                            .when_some(action, |row, act| {
                                let label = if installing {
                                    match act {
                                        MissingDepAction::InstallPm(k) => {
                                            format!("Installing {}...", k.short_name())
                                        }
                                        MissingDepAction::OpenAppFolder => {
                                            action_label.unwrap_or("Open Folder").to_string()
                                        }
                                    }
                                } else {
                                    action_label.unwrap_or("Fix").to_string()
                                };
                                let icon = match act {
                                    MissingDepAction::InstallPm(_) => IconName::Download,
                                    MissingDepAction::OpenAppFolder => IconName::FolderOpen,
                                };
                                let btn = Button::new(SharedString::from(format!(
                                    "dep-action-{notice_id}"
                                )))
                                .primary()
                                .xsmall()
                                .loading(installing)
                                .icon(icon)
                                .label(label)
                                .when_some(action_tooltip, |b, tip| b.tooltip(tip))
                                .on_click(move |_, _, cx| {
                                    v_action.update(cx, |app, cx| match act {
                                        MissingDepAction::InstallPm(kind) => {
                                            app.install_or_update_pm_dependency(kind, false, cx);
                                        }
                                        MissingDepAction::OpenAppFolder => {
                                            app.open_app_install_folder(cx);
                                        }
                                    });
                                });
                                row.child(btn)
                            })
                            .when(dismissible, |row| {
                                row.child(
                                    Button::new(SharedString::from(format!(
                                        "dep-dismiss-{notice_id}"
                                    )))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::X)
                                    .tooltip("Dismiss for this session")
                                    .on_click(
                                        move |_, _, cx| {
                                            v_dismiss.update(cx, |app, cx| {
                                                app.state
                                                    .dismissed_dep_banners
                                                    .insert(notice_id.to_string());
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                            }),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// Opens the directory containing the running Altair executable, reporting any failure visibly.
    pub(super) fn open_app_install_folder(&mut self, cx: &mut Context<Self>) {
        let dir = match std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(altair_core::strip_verbatim_prefix))
        {
            Some(d) => d,
            None => {
                self.push_toast(
                    Some("Folder Error"),
                    "Could not determine Altair's executable folder.".to_string(),
                    Some(ToastLevel::Error),
                    cx,
                );
                return;
            }
        };
        #[cfg(windows)]
        let spawn_res = std::process::Command::new("explorer.exe").arg(&dir).spawn();
        #[cfg(not(windows))]
        let spawn_res: std::io::Result<std::process::Child> = Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "File Explorer is only available on Windows",
        ));
        if let Err(err) = spawn_res {
            let msg = format!("Could not open folder {}: {err}", dir.display());
            tracing::warn!("{msg}");
            self.push_toast(Some("Folder Error"), msg, Some(ToastLevel::Error), cx);
        } else {
            self.push_toast(
                None,
                format!("Opened app folder: {}", dir.display()),
                Some(ToastLevel::Info),
                cx,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::compute_missing_dependencies;
    use altair_core::AltairSettings;
    use altair_pm::{PackageManagerKind, PackageManagerStatus};
    use std::collections::HashSet;

    fn status(kind: PackageManagerKind, installed: bool) -> PackageManagerStatus {
        PackageManagerStatus {
            kind,
            installed,
            version: None,
            available_version: None,
            exe_path: None,
            note: String::new(),
        }
    }

    #[test]
    fn computes_only_relevant_enabled_missing_dependency_banners() {
        let mut settings = AltairSettings {
            enable_winget: false,
            enable_msstore: false,
            enable_scoop: true,
            enable_chocolatey: true,
            ..Default::default()
        };

        let deps = vec![
            status(PackageManagerKind::Winget, false),
            status(PackageManagerKind::Scoop, true),
            status(PackageManagerKind::Git, false),
            status(PackageManagerKind::Chocolatey, false),
        ];

        let notices = compute_missing_dependencies(&settings, &deps, None, &HashSet::new(), true);
        let ids: Vec<&str> = notices.iter().map(|n| n.id).collect();
        assert_eq!(ids, vec!["elevator", "git", "choco"]);

        let mut dismissed = HashSet::new();
        dismissed.insert("git".to_string());
        settings.enable_winget = true;
        let notices2 = compute_missing_dependencies(&settings, &deps, None, &dismissed, false);
        let ids2: Vec<&str> = notices2.iter().map(|n| n.id).collect();
        assert_eq!(ids2, vec!["winget", "choco"]);
    }
}
