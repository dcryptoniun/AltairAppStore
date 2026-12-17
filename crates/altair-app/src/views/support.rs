use crate::app::AltairApp;
use crate::components::{altair_logo, badge_pill, hover_card_div, sticky_page};
use crate::state::{AltairState, Screen};
use crate::toasts::ToastLevel;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const BUG_REPORT_URL: &str =
    "https://github.com/dcryptoniun/AltairAppStore/issues/new?template=bug_report.yml";
const FEATURE_REQUEST_URL: &str =
    "https://github.com/dcryptoniun/AltairAppStore/issues/new?template=feature_request.yml";
const APP_SUBMISSION_URL: &str =
    "https://github.com/dcryptoniun/AltairAppStore/issues/new?template=app_submission.yml";
const ALL_ISSUES_URL: &str = "https://github.com/dcryptoniun/AltairAppStore/issues";

/// Dedicated Support, Bug Reporting & Feature Request Screen.
pub fn render_support(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let logs_dir = state.paths.logs_dir();
    let data_dir = state.paths.data_dir.clone();

    let header = div()
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().accent.opacity(0.35))
        .child(
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_4()
                        .items_center()
                        .child(altair_logo(52.0))
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(badge_pill(
                                    "GITHUB ISSUES • COMMUNITY SUPPORT",
                                    cx.theme().accent,
                                    cx.theme().accent.opacity(0.16),
                                ))
                                .child(
                                    div()
                                        .text_2xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("support-title")),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .max_w(px(720.0))
                        .child(state.t("support-subtitle")),
                ),
        );

    let body = v_flex()
        .gap_5()
        .w_full()
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap_4()
                .child(action_card(
                    "sup-card-bug",
                    "Report a Bug / Issue",
                    "Report crashes, WinGet/Scoop parsing errors, UI glitches, or startup issues using the Bug Report template.",
                    "Open Bug Report Form",
                    IconName::Bug,
                    true,
                    BUG_REPORT_URL,
                    cx,
                ))
                .child(action_card(
                    "sup-card-feat",
                    "Request a Feature",
                    "Propose new storefront features, keyboard workflows, package manager options, or Starter Pack improvements.",
                    "Open Feature Request Form",
                    IconName::Sparkles,
                    true,
                    FEATURE_REQUEST_URL,
                    cx,
                ))
                .child(action_card(
                    "sup-card-app",
                    "Suggest a Curated App",
                    "Recommend an awesome free/open-source Windows app or utility for Altair's curated catalog.",
                    "Submit App Suggestion",
                    IconName::Package,
                    false,
                    APP_SUBMISSION_URL,
                    cx,
                ))
                .child(action_card(
                    "sup-card-all",
                    "Browse Open Issues",
                    "Check existing discussions, known issues, and active roadmap fixes on GitHub before posting.",
                    "View All GitHub Issues",
                    IconName::Github,
                    false,
                    ALL_ISSUES_URL,
                    cx,
                )),
        )
        .child({
            let v_open_logs = view.clone();
            let v_exp_logs = view.clone();
            let v_clr_logs = view.clone();
            let event_count = state.audit_logs.len();
            div()
                .p_5()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(260.0))
                                .gap_1()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("support-activity-logs-title")),
                                        )
                                        .child(badge_pill(
                                            &format!("{event_count} events"),
                                            cx.theme().primary,
                                            cx.theme().primary.opacity(0.14),
                                        ))
                                        .child(badge_pill(
                                            &match state.settings.audit_log_retention_days {
                                                0 => "Retention: Manual".to_string(),
                                                d => format!("Auto-prune: {d}d"),
                                            },
                                            cx.theme().muted_foreground,
                                            cx.theme().secondary,
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("support-activity-logs-desc")),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child(
                                    Button::new("sup-activity-open")
                                        .primary()
                                        .small()
                                        .icon(IconName::ScrollText)
                                        .label(state.t("support-activity-logs-open"))
                                        .tooltip("Browse, filter, and search persistent Activity Logs")
                                        .on_click(move |_, _, cx| {
                                            v_open_logs.update(cx, |app, cx| {
                                                app.navigate(Screen::Logs, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("sup-activity-export")
                                        .outline()
                                        .small()
                                        .icon(IconName::Download)
                                        .label(state.t("logs-export"))
                                        .tooltip("Export Activity Logs to .txt or .jsonl")
                                        .on_click(move |_, window, cx| {
                                            v_exp_logs.update(cx, |app, cx| {
                                                app.export_audit_logs(window, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("sup-activity-clear")
                                        .danger()
                                        .outline()
                                        .small()
                                        .icon(IconName::Trash)
                                        .label(state.t("logs-clear"))
                                        .tooltip("Clear persistent Activity Logs history on disk")
                                        .on_click(move |_, _, cx| {
                                            v_clr_logs.update(cx, |app, cx| {
                                                app.clear_audit_logs(cx);
                                            });
                                        }),
                                ),
                        ),
                )
        })
        .child(
            div()
                .p_5()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(260.0))
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child("Local Diagnostics & Documentation"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "Altair v{} • App Data: {} (crash & debug runtime logs stored separately from Activity Logs)",
                                            env!("CARGO_PKG_VERSION"),
                                            data_dir.display()
                                        )),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child({
                                    let v_diag = view.clone();
                                    Button::new("sup-copy-diag")
                                        .outline()
                                        .small()
                                        .icon(IconName::Copy)
                                        .label("Copy Diagnostics")
                                        .tooltip("Copy Altair version, PM status, and recent errors for GitHub issues")
                                        .on_click(move |_, _, cx| {
                                            v_diag.update(cx, |app, cx| {
                                                let diag = app.state.build_diagnostic_summary();
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    diag,
                                                ));
                                                app.push_toast(
                                                    None,
                                                    "Copied diagnostic summary to clipboard",
                                                    Some(ToastLevel::Success),
                                                    cx,
                                                );
                                            });
                                        })
                                })
                                .child(
                                    Button::new("sup-open-logs")
                                        .outline()
                                        .small()
                                        .icon(IconName::FolderOpen)
                                        .label("Open Logs Folder")
                                        .tooltip("Open local Altair logs directory in File Explorer")
                                        .on_click(move |_, _, cx| {
                                            cx.open_with_system(&logs_dir);
                                        }),
                                )
                                .child(
                                    Button::new("sup-open-website")
                                        .outline()
                                        .small()
                                        .icon(IconName::Globe)
                                        .label("Website (altair.gerstudio.com)")
                                        .tooltip("Open Altair App Store website in your browser")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://altair.gerstudio.com");
                                        }),
                                )
                                .child(
                                    Button::new("sup-open-docs")
                                        .primary()
                                        .small()
                                        .icon(IconName::BookOpen)
                                        .label("Documentation")
                                        .tooltip("Open online documentation at altair.gerstudio.com/docs")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://altair.gerstudio.com/docs");
                                        }),
                                ),
                        ),
                ),
        )
        .child({
            let faqs: &[(&str, &str)] = &[
                (
                    "Why does Windows Defender SmartScreen or an antivirus flag Altair?",
                    "Altair App Store is 100% open-source and currently unsigned until OV/Trusted code signing is funded. Every official release is scanned by ClamAV and VirusTotal v3 in GitHub Actions and ships with SHA256SUMS.txt plus GitHub SLSA Build Provenance attestations so you can verify exact binary hashes before running.",
                ),
                (
                    "Why do some apps ask for UAC Admin while Scoop installs do not?",
                    "Machine-wide installers (Chocolatey or All-Users WinGet installers) require Administrator privileges, which Altair batches cleanly through a single UAC prompt using altair-elevator.exe. User-scoped Scoop packages install cleanly into your user folder without touching Administrator permissions.",
                ),
                (
                    "What are 'Unmanaged' apps and how can I track updates via GitHub?",
                    "Unmanaged apps are programs found in Windows Add/Remove Programs that weren't matched to WinGet, Scoop, or Chocolatey. Open any Unmanaged app's Details page (or click Track GitHub in Library) to link its GitHub repository (owner/repo). GitHub Releases checks use HTTPS directly—Git for Windows does not need to be installed.",
                ),
                (
                    "What is the difference between Queue Terminal, Activity Logs, and Diagnostic Logs?",
                    "The Activity Queue Terminal shows live streaming CLI output for active tasks; Persistent Activity Logs (auto-pruned after 15 days by default, configurable in Settings → Logs & Queue) record historical installs, updates, and setting edits; Local Diagnostic Logs (auto-pruned after 14 days by default) store local debug & trace files and never leave your PC unless you attach them to a GitHub issue.",
                ),
                (
                    "Why did a package fail with 0x8A150114 or warn '! Host Changed'?",
                    "WinGet error 0x8A150114 means the publisher's manifest sets UpgradeBehavior: deny—use Clean Upgrade in the Queue row to replace cleanly. '! Host Changed' alerts you when a Scoop or WinGet package's download domain changed between versions.",
                ),
                (
                    "How does Clean Uninstall protect shared apps and user folders?",
                    "After uninstalling an app, Altair scans AppData and read-only ProgramData while cross-checking remaining installed software and running processes. NTFS junctions and symlinks are always refused, shared publisher directories default unchecked, and only your checked Safe folders are removed.",
                ),
                (
                    "Why add a GitHub Token (PAT), how do I create one, and how is it stored?",
                    "Unauthenticated GitHub API requests share a 60 requests/hour IP limit, which can rate-limit users tracking many GitHub repositories. Creating a Fine-Grained read-only PAT raises this quota to 5,000 requests/hour and skips redundant downloads using HTTP ETag caching.\n\nSteps to create one safely:\n1. In Settings → Packages & Hooks (or github.com/settings/personal-access-tokens/new), open the GitHub Fine-Grained Token page.\n2. Give it a name (e.g. Altair) and pick an expiration.\n3. Under Repository access, select \"Public Repositories (read-only)\" — leave all Account and Write permissions disabled.\n4. Generate the token, paste it into GitHub API Authentication, and click Save Token. Altair stores it encrypted in Windows Credential Manager (never in plaintext config files).",
                ),
                (
                    "How do Dual-Source updates (e.g. WinGet + GitHub) choose which updater runs?",
                    "Altair tracks where an app was originally installed (Installed via WinGet/ARP) separately from where a newer release was found (Update via GitHub). Native package managers (WinGet, Scoop, Chocolatey, Microsoft Store) always take precedence when they already publish an update; GitHub Releases acts as a clean fallback—or takes priority only when you explicitly set GitHub as that app's Preferred Source in Install Options.",
                ),
                (
                    "How do Microsoft Store, Cargo, PowerShell Gallery, Bun, pip, npm, vcpkg, and other Dev Tools search & install work?",
                    "Type any app name, WinGet ID (e.g. Microsoft.PowerToys), Microsoft Store ID/name, GitHub slug (owner/repo), or developer package name into the top search bar (Altair automatically jumps to Browse) or filter directly in Browse by source chip (`Store`, `npm`, `Cargo`, `PSGallery`, `Bun`, `pipx`, `uv`, `pip`, `.NET`, `vcpkg`). For package managers with online live search (WinGet/MS Store, npm, Cargo, PowerShell Gallery, Bun, NuGet/.NET, GitHub) matching packages appear automatically; for local-only toolchains (`pipx`, `uv tool`, `pip`, `vcpkg`), type the exact package name and install with one click. Detected runtimes are enabled automatically in Settings → Packages & Hooks (and missing runtimes offer one-click setup).",
                ),
                (
                    "How do Scheduled Installed-Package Backups, Copy Limits, and Browser/Secret Gist work?",
                    "Configure automatic snapshots in Settings → Backup using Altair `.toml` bundles and/or UniGetUI `.ubundle` files (with timestamps enabled by default). When Keep Copies reaches your retention limit, the oldest matching backup file is automatically removed before writing each new copy. You can sync automatically to a Secret GitHub Gist (PAT with `gist` scope) or use Browser Gist to copy your formatted backup and open `gist.github.com` manually without any token.",
                ),
                (
                    "How does Official Altair Catalog differ from Custom Catalog URLs, and what are the shortcuts?",
                    "In Settings → Packages & Hooks, the Official Altair Catalog (`dcryptoniun/altair-catalog`) is pinned read-only for integrity so third-party URLs cannot overwrite it—you can enable/disable it cleanly via toggle, or configure a separate optional Custom Catalog HTTPS URL. Built-in screen navigation shortcuts follow the left sidebar order (`Ctrl+1` Discover through `Ctrl+9` Support, `Ctrl+0` About, `Ctrl+L` Persistent Logs) and are listed in Settings → Shortcuts.",
                ),
            ];

            div()
                .p_5()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    v_flex()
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
                                                .text_base()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("support-faq-title")),
                                        )
                                        .child(badge_pill(
                                            &format!("{} topics", faqs.len()),
                                            cx.theme().accent,
                                            cx.theme().accent.opacity(0.14),
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("support-faq-subtitle")),
                                ),
                        )
                        .children(faqs.iter().enumerate().map(|(idx, (q, a))| {
                            let expanded = state.support_faq_expanded == Some(idx);
                            let v_faq = view.clone();
                            let border = cx.theme().border;
                            let accent = cx.theme().accent;
                            div()
                                .id(SharedString::from(format!("sup-faq-{idx}")))
                                .p_3p5()
                                .rounded(px(10.0))
                                .bg(cx.theme().secondary)
                                .border_1()
                                .border_color(if expanded {
                                    accent.opacity(0.55)
                                } else {
                                    border.opacity(0.75)
                                })
                                .cursor_pointer()
                                .hover(move |s| s.border_color(accent.opacity(0.5)))
                                .on_click(move |_, _, cx| {
                                    v_faq.update(cx, |app, cx| {
                                        app.state.support_faq_expanded =
                                            if app.state.support_faq_expanded == Some(idx) {
                                                None
                                            } else {
                                                Some(idx)
                                            };
                                        cx.notify();
                                    });
                                })
                                .child(
                                    v_flex()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(cx.theme().foreground)
                                                        .child(*q),
                                                )
                                                .child(
                                                    Icon::new(if expanded {
                                                        IconName::ChevronUp
                                                    } else {
                                                        IconName::ChevronDown
                                                    })
                                                    .xsmall()
                                                    .text_color(cx.theme().muted_foreground),
                                                ),
                                        )
                                        .when(expanded, |this| {
                                            this.child(
                                                div()
                                                    .pt_1()
                                                    .border_t_1()
                                                    .border_color(border.opacity(0.5))
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(*a),
                                            )
                                        }),
                                )
                        })),
                )
        });

    sticky_page(
        "scroll-support",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn action_card(
    id: &'static str,
    title: &str,
    desc: &str,
    btn_label: &str,
    icon: IconName,
    primary_style: bool,
    target_url: &'static str,
    cx: &App,
) -> Stateful<Div> {
    let btn = Button::new(SharedString::from(format!("{id}-btn")))
        .icon(icon)
        .label(btn_label.to_string());
    let btn = if primary_style {
        btn.primary()
    } else {
        btn.outline()
    };

    hover_card_div(id, cx)
        .p_5()
        .rounded(px(12.0))
        .cursor_pointer()
        .on_click(move |_, _, cx| cx.open_url(target_url))
        .child(
            v_flex()
                .gap_3()
                .justify_between()
                .child(
                    v_flex()
                        .gap_1p5()
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(title.to_string()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(desc.to_string()),
                        ),
                )
                .child(
                    h_flex()
                        .justify_start()
                        .child(btn.on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            cx.open_url(target_url);
                        })),
                ),
        )
}
