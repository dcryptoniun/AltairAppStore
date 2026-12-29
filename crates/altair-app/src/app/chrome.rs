use super::*;

impl AltairApp {
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let collapsed = self.state.sidebar_collapsed;
        let view = cx.entity();
        let update_count = self.state.actionable_updates_count();
        let dup_count = self.state.duplicate_groups.len();
        let active_queue = self
            .state
            .queue
            .iter()
            .filter(|t| t.status.is_active())
            .count();

        let overlay_visible = self.shortcut_overlay_visible();

        let nav_item = |label: String,
                        icon: IconName,
                        target: Screen,
                        badge: Option<usize>,
                        shortcut: Option<&'static str>| {
            let active = self.state.screen == target
                || (target == Screen::Support && self.state.screen == Screen::Logs);
            let is_updates = target == Screen::Updates;
            let is_library = target == Screen::Library;
            let is_about = target == Screen::About;
            let about_unread = is_about && self.state.has_unread_changelog();
            let about_self_update = is_about && self.state.has_ready_self_update_badge().is_some();
            let v = view.clone();
            let target_click = target.clone();
            let mut item = SidebarMenuItem::new(label)
                .icon(icon)
                .active(active)
                .on_click(move |_, _, cx| {
                    let scr = target_click.clone();
                    v.update(cx, |app, cx| app.navigate(scr, cx));
                });
            let mut collapsed_dot: Option<Hsla> = None;
            let show_count = badge.filter(|&c| c > 0);
            if show_count.is_some() {
                if is_updates {
                    collapsed_dot = Some(rgb(0xDC_26_26).into());
                } else if is_library {
                    collapsed_dot = Some(cx.theme().warning);
                } else if target == Screen::Queue || is_about {
                    collapsed_dot = Some(if about_self_update {
                        cx.theme().success
                    } else {
                        cx.theme().primary
                    });
                }
            }
            if !collapsed && (show_count.is_some() || (overlay_visible && shortcut.is_some())) {
                let sc_label = if overlay_visible { shortcut } else { None };
                item = item.suffix(move |_, cx| {
                    h_flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_1()
                        .when_some(show_count, |row, count| {
                            let text = if is_library {
                                format!("{count} dup")
                            } else if is_about && about_unread && !about_self_update {
                                "NEW".to_string()
                            } else if count > 99 {
                                "99+".to_string()
                            } else {
                                count.to_string()
                            };
                            row.child(
                                div()
                                    .flex()
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_center()
                                    .h(px(20.0))
                                    .min_w(px(20.0))
                                    .px_1p5()
                                    .mr_0p5()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(rgba(0xFF_FF_FF_2A))
                                    .bg(if is_updates {
                                        rgb(0xDC_26_26).into()
                                    } else if is_library {
                                        cx.theme().warning
                                    } else if about_self_update {
                                        cx.theme().success
                                    } else {
                                        cx.theme().primary
                                    })
                                    .child(
                                        div()
                                            .text_color(if is_library {
                                                rgb(0x18_18_1B).into()
                                            } else {
                                                Hsla::from(rgb(0xFF_FF_FF))
                                            })
                                            .text_xs()
                                            .font_bold()
                                            .line_height(relative(1.0))
                                            .child(text),
                                    ),
                            )
                        })
                        .when_some(sc_label, |row, sc| {
                            row.child(
                                div()
                                    .flex_shrink_0()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(4.0))
                                    .bg(cx.theme().primary.opacity(0.16))
                                    .border_1()
                                    .border_color(cx.theme().primary.opacity(0.45))
                                    .text_color(cx.theme().primary)
                                    .text_xs()
                                    .font_semibold()
                                    .line_height(relative(1.0))
                                    .child(sc),
                            )
                        })
                });
            }
            AltairSidebarItem {
                item,
                collapsed,
                collapsed_dot,
            }
        };

        Sidebar::new("altair-sidebar")
            .w(px(220.0))
            .collapsed(collapsed)
            .collapsible(true)
            .header(SidebarHeader::new().child(if collapsed {
                h_flex()
                    .w_full()
                    .justify_center()
                    .items_center()
                    .child(
                        SidebarToggleButton::new()
                            .collapsed(true)
                            .accessibility_label("Expand sidebar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sidebar(cx);
                            })),
                    )
                    .into_any_element()
            } else {
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(altair_logo(22.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(cx.theme().foreground)
                                    .child("Altair"),
                            ),
                    )
                    .child(
                        SidebarToggleButton::new()
                            .collapsed(false)
                            .accessibility_label("Collapse sidebar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sidebar(cx);
                            })),
                    )
                    .into_any_element()
            }))
            .child(
                SidebarGroup::new(self.state.t("nav-section-store")).child(
                    AltairSidebarMenu::new()
                        .child(nav_item(
                            self.state.t("nav-discover"),
                            IconName::LayoutDashboard,
                            Screen::Discover,
                            None,
                            Some("Ctrl+1"),
                        ))
                        .child(nav_item(
                            self.state.t("nav-browse"),
                            IconName::Folder,
                            Screen::Browse,
                            None,
                            Some("Ctrl+2"),
                        ))
                        .child(nav_item(
                            self.state.t("nav-packs"),
                            IconName::Star,
                            Screen::Packs,
                            None,
                            Some("Ctrl+3"),
                        )),
                ),
            )
            .child(
                SidebarGroup::new(self.state.t("nav-section-manage")).child(
                    AltairSidebarMenu::new()
                        .child(nav_item(
                            self.state.t("nav-library"),
                            IconName::FolderOpen,
                            Screen::Library,
                            (dup_count > 0).then_some(dup_count),
                            Some("Ctrl+4"),
                        ))
                        .child(nav_item(
                            self.state.t("nav-updates"),
                            IconName::ArrowDown,
                            Screen::Updates,
                            Some(update_count),
                            Some("Ctrl+6"),
                        ))
                        .child(nav_item(
                            self.state.t("nav-queue"),
                            IconName::Inbox,
                            Screen::Queue,
                            Some(active_queue),
                            Some("Ctrl+7"),
                        )),
                ),
            )
            .child(
                SidebarGroup::new(self.state.t("nav-section-system")).child(
                    AltairSidebarMenu::new()
                        .child(nav_item(
                            self.state.t("nav-startup"),
                            IconName::Rocket,
                            Screen::Startup,
                            None,
                            Some("Ctrl+5"),
                        ))
                        .child(nav_item(
                            self.state.t("nav-cleaner"),
                            IconName::Trash,
                            Screen::Cleaner,
                            self.state
                                .cleaner
                                .scan
                                .as_ref()
                                .map(|s| s.selected_item_count())
                                .filter(|&n| n > 0),
                            None,
                        ))
                        .child(nav_item(
                            self.state.t("nav-debloater"),
                            IconName::Sparkles,
                            Screen::Debloater,
                            (!self.state.debloat.drift_items.is_empty())
                                .then_some(self.state.debloat.drift_items.len()),
                            None,
                        ))
                        .child(nav_item(
                            self.state.t("nav-recovery"),
                            IconName::ShieldCheck,
                            Screen::Recovery,
                            self.state
                                .restore_points_status
                                .as_ref()
                                .map(|s| s.points.len())
                                .filter(|&n| n > 0),
                            None,
                        )),
                ),
            )
            .child(
                SidebarGroup::new(self.state.t("nav-section-app")).child(
                    AltairSidebarMenu::new()
                        .child(nav_item(
                            self.state.t("nav-settings"),
                            IconName::Settings,
                            Screen::Settings,
                            None,
                            Some("Ctrl+8"),
                        ))
                        .child(nav_item(
                            self.state.t("nav-support"),
                            IconName::HandHelping,
                            Screen::Support,
                            None,
                            Some("Ctrl+9"),
                        ))
                        .child(nav_item(
                            self.state.t("nav-about"),
                            IconName::Info,
                            Screen::About,
                            self.state
                                .has_ready_self_update_badge()
                                .or_else(|| self.state.has_unread_changelog().then_some(1)),
                            Some("Ctrl+0"),
                        )),
                ),
            )
            .footer(
                SidebarFooter::new().child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(h_flex().gap_1p5().items_center().when(!collapsed, |this| {
                            this.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(concat!("Altair v", env!("CARGO_PKG_VERSION"))),
                            )
                            .when(is_debug_build(), |b| {
                                b.child(dev_build_badge("sb-dev-badge", cx))
                            })
                        }))
                        .child(
                            Button::new("sb-github-repo")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Github)
                                .tooltip("Open Altair App Store repository on GitHub")
                                .on_click(|_, _, cx| {
                                    cx.open_url("https://github.com/dcryptoniun/AltairAppStore")
                                }),
                        ),
                ),
            )
            .into_any_element()
    }

    pub(super) fn render_titlebar(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let v_pal = cx.entity();
        let v_ref = cx.entity();
        let v_sup = cx.entity();
        let shortcut_txt =
            KeyboardShortcuts::format_display(&self.state.settings.shortcuts.command_palette);
        let palette_tooltip =
            format!("Command Palette ({shortcut_txt}) — jump to apps, screens, or actions");
        let refresh_tooltip = format!(
            "Rescan Windows installed apps and check pending updates ({})",
            KeyboardShortcuts::format_display(&self.state.settings.shortcuts.refresh)
        );

        let search_width = self.state.settings.search_bar_width;
        let compact_titlebar = width < 1280.0;
        let full_search = compact_titlebar || search_width == SearchBarWidth::FullWidth;

        let overlay_visible = self.shortcut_overlay_visible();
        let search_shortcut_txt =
            KeyboardShortcuts::format_display(&self.state.settings.shortcuts.focus_search);
        let refresh_shortcut_txt =
            KeyboardShortcuts::format_display(&self.state.settings.shortcuts.refresh);
        let palette_shortcut_txt = shortcut_txt.clone();

        TitleBar::new()
            .h(px(44.0))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_3()
                    // Left wing: logo + app name + DEV indicator (in debug) + Sponsor button
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap_2p5()
                            .items_center()
                            .child(altair_logo(22.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child("Altair App Store"),
                            )
                            .when(is_debug_build(), |this| {
                                this.child(dev_build_badge("tb-dev-badge", cx))
                            })
                            .child(
                                div().occlude().child(
                                    Button::new("tb-sponsor")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Heart)
                                        .when(!compact_titlebar, |b| b.label(self.state.t("tb-sponsor")))
                                        .tooltip("Support open-source Altair App Store development")
                                        .on_click(move |_, _, cx| {
                                            v_sup.update(cx, |app, cx| {
                                                app.navigate(Screen::About, cx);
                                            });
                                        }),
                                ),
                            )
                            .child(
                                div().occlude().child(
                                    Button::new("tb-star-github")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Star)
                                        .when(!compact_titlebar, |b| b.label(self.state.t("tb-star-github")))
                                        .tooltip("Star Altair App Store on GitHub")
                                        .on_click(|_, _, cx| {
                                            cx.open_url(
                                                "https://github.com/dcryptoniun/AltairAppStore",
                                            );
                                        }),
                                ),
                            ),
                    )
                    // Center: configurable search input paired cleanly with icon-only Command Palette trigger
                    .child(
                        h_flex()
                            .map(|d| match search_width {
                                _ if compact_titlebar => d.flex_1().min_w_0(),
                                SearchBarWidth::Compact => d.w(px(380.0)).max_w(px(460.0)).flex_shrink(1.0),
                                SearchBarWidth::Comfortable => {
                                    d.w(px(540.0)).max_w(px(620.0)).flex_shrink(1.0)
                                }
                                SearchBarWidth::FullWidth => d.flex_1().min_w(px(240.0)),
                            })
                            .items_center()
                            .gap_1()
                            .p(px(2.0))
                            .rounded(px(9.0))
                            .bg(cx.theme().secondary.opacity(0.45))
                            .border_1()
                            .border_color(cx.theme().border)
                            .occlude()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        Input::new(&self.search_input)
                                            .cleanable(true)
                                            .prefix(Icon::new(IconName::Search).small()),
                                    ),
                            )
                            .when(overlay_visible, |row| {
                                row.child(shortcut_keycap_pill(&search_shortcut_txt, cx))
                            })
                            .child(
                                Button::new("tb-palette")
                                    .outline()
                                    .small()
                                    .icon(IconName::Terminal)
                                    .when(overlay_visible, |b| b.label(palette_shortcut_txt.clone()))
                                    .tooltip(palette_tooltip)
                                    .on_click(move |_, window, cx| {
                                        v_pal.update(cx, |app, cx| {
                                            app.state.command_palette_open =
                                                !app.state.command_palette_open;
                                            if app.state.command_palette_open {
                                                app.palette_input
                                                    .focus_handle(cx)
                                                    .focus(window, cx);
                                            }
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    // Right wing: Self-Update CTA (when available/ready) + Refresh
                    .child(
                        h_flex()
                            .when(!full_search, |this| this.flex_1().min_w_0())
                            .when(full_search, |this| this.flex_shrink_0())
                            .justify_end()
                            .gap_1p5()
                            .items_center()
                            .occlude()
                            .when_some(
                                {
                                    let active_q = self.state.active_queue_count();
                                    let deferred = self.state.pending_self_update_after_queue;
                                    match &self.state.self_update {
                                        SelfUpdateStatus::ReadyToInstall { release, .. }
                                            if deferred && active_q > 0 =>
                                        {
                                            Some(TitleBarUpdateAction::Deferred {
                                                tag: release.tag_name.clone(),
                                                active: active_q,
                                            })
                                        }
                                        SelfUpdateStatus::Available(release)
                                            if deferred && active_q > 0 =>
                                        {
                                            Some(TitleBarUpdateAction::Deferred {
                                                tag: release.tag_name.clone(),
                                                active: active_q,
                                            })
                                        }
                                        SelfUpdateStatus::ReadyToInstall { release, .. } => {
                                            Some(TitleBarUpdateAction::Restart {
                                                tag: release.tag_name.clone(),
                                                active: active_q,
                                            })
                                        }
                                        SelfUpdateStatus::Downloading { release, percent } => {
                                            Some(TitleBarUpdateAction::Downloading {
                                                tag: release.tag_name.clone(),
                                                percent: *percent,
                                            })
                                        }
                                        SelfUpdateStatus::Available(release) => Some(
                                            TitleBarUpdateAction::Download(Box::new(release.clone())),
                                        ),
                                        _ => None,
                                    }
                                },
                                |this, action| {
                                    let v_su = cx.entity();
                                    let (icon, label, tooltip, loading) = match &action {
                                        TitleBarUpdateAction::Deferred { tag, active } => (
                                            IconName::RefreshCw,
                                            format!("Restart {tag} ({active} queued)"),
                                            "Auto-restart queued until Activity Queue finishes — click to cancel",
                                            true,
                                        ),
                                        TitleBarUpdateAction::Restart { tag, active }
                                            if *active > 0 =>
                                        {
                                            (
                                                IconName::Rocket,
                                                format!("Queue Restart {tag}"),
                                                "Schedule verified Altair update & restart automatically after active queue tasks finish",
                                                false,
                                            )
                                        }
                                        TitleBarUpdateAction::Restart { tag, .. } => (
                                            IconName::Rocket,
                                            format!("Restart {tag}"),
                                            "Install verified Altair update & restart immediately",
                                            false,
                                        ),
                                        TitleBarUpdateAction::Downloading { tag, percent } => (
                                            IconName::Download,
                                            format!("Updating {tag} ({percent:.0}%)"),
                                            "Downloading & SHA-256 verifying Altair update...",
                                            true,
                                        ),
                                        TitleBarUpdateAction::Download(rel) => (
                                            IconName::CircleArrowUp,
                                            format!("Update {}", rel.tag_name),
                                            "Download & SHA-256 verify Altair update directly",
                                            false,
                                        ),
                                    };
                                    this.child(
                                        Button::new("tb-self-update")
                                            .primary()
                                            .xsmall()
                                            .icon(icon)
                                            .loading(loading)
                                            .label(label)
                                            .tooltip(tooltip)
                                            .on_click(move |_, window, cx| match &action {
                                                TitleBarUpdateAction::Deferred { .. } => {
                                                    v_su.update(cx, |app, cx| {
                                                        app.cancel_deferred_self_update(cx);
                                                    });
                                                }
                                                TitleBarUpdateAction::Restart { .. } => {
                                                    v_su.update(cx, |app, cx| {
                                                        app.apply_self_update_and_restart(
                                                            window, cx,
                                                        );
                                                    });
                                                }
                                                TitleBarUpdateAction::Download(rel) => {
                                                    let rel_owned = (**rel).clone();
                                                    v_su.update(cx, |app, cx| {
                                                        app.start_self_update_download(
                                                            rel_owned, cx,
                                                        );
                                                    });
                                                }
                                                TitleBarUpdateAction::Downloading { .. } => {}
                                            }),
                                    )
                                },
                            )
                            // TitleBar live queue activity pill (replaces overlapping bottom-right overlay)
                            .when_some(self.state.titlebar_activity_summary(), |this, summary| {
                                let v_q = cx.entity();
                                let tip = summary.tooltip;
                                let reduced = self.state.effective_reduced_motion();
                                let chip = Button::new("tb-queue-activity")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::LoaderCircle)
                                    .loading(true)
                                    .label(summary.label)
                                    .tooltip(tip)
                                    .on_click(move |_, _, cx| {
                                        v_q.update(cx, |app, cx| {
                                            app.navigate(Screen::Queue, cx);
                                        });
                                    });
                                this.child(animate_fade("tb-queue-activity-anim", reduced, chip))
                            })
                            .when(!self.state.is_effective_online(), |this| {
                                let v_net = cx.entity();
                                let reduced = self.state.effective_reduced_motion();
                                let chip = Button::new("tb-offline")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::TriangleAlert)
                                    .label("Offline")
                                    .tooltip("No internet connection detected — click to re-check or override")
                                    .on_click(move |_, _, cx| {
                                        v_net.update(cx, |app, cx| {
                                            app.recheck_or_override_connectivity(cx);
                                        });
                                    });
                                this.child(animate_fade("tb-offline-anim", reduced, chip))
                            })
                            .child(
                                Button::new("tb-refresh")
                                    .outline()
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .when(overlay_visible, |b| b.label(refresh_shortcut_txt))
                                    .loading(self.state.scanning_inventory)
                                    .tooltip(refresh_tooltip)
                                    .on_click(move |_, _, cx| {
                                        v_ref.update(cx, |app, cx| {
                                            app.refresh_installed_inventory(true, cx)
                                        });
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_self_update_banner(
        &self,
        view: &Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        if self.state.screen == Screen::About {
            return None;
        }
        let SelfUpdateStatus::ReadyToInstall { release, .. } = &self.state.self_update else {
            return None;
        };
        let active_q = self.state.active_queue_count();
        let deferred = self.state.pending_self_update_after_queue && active_q > 0;
        let v_inst = view.clone();
        let v_cancel = view.clone();
        let v_chg = view.clone();
        let banner = h_flex()
            .justify_between()
            .items_center()
            .px_4()
            .py_2p5()
            .rounded(px(10.0))
            .bg(cx.theme().success.opacity(0.14))
            .border_1()
            .border_color(cx.theme().success.opacity(0.4))
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .child(if deferred {
                        format!(
                            "Altair {} is verified & ready — waiting for {active_q} active queue task(s) to finish before restarting.",
                            release.tag_name
                        )
                    } else if active_q > 0 {
                        format!(
                            "Altair {} is downloaded & SHA-256 verified. Queue restart to apply automatically after {active_q} active task(s) finish.",
                            release.tag_name
                        )
                    } else {
                        format!(
                            "Altair {} is downloaded & SHA-256 verified. Restart now to apply the update.",
                            release.tag_name
                        )
                    }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("su-banner-notes")
                            .outline()
                            .xsmall()
                            .label("Changelog")
                            .on_click(move |_, _, cx| {
                                v_chg.update(cx, |app, cx| {
                                    app.state.about_changelog_expanded = true;
                                    app.navigate(Screen::About, cx);
                                });
                            }),
                    )
                    .child(if deferred {
                        Button::new("su-banner-cancel-restart")
                            .outline()
                            .xsmall()
                            .icon(IconName::X)
                            .label("Cancel Auto-Restart")
                            .on_click(move |_, _, cx| {
                                v_cancel.update(cx, |app, cx| {
                                    app.cancel_deferred_self_update(cx);
                                });
                            })
                    } else {
                        Button::new("su-banner-restart")
                            .primary()
                            .xsmall()
                            .icon(IconName::Rocket)
                            .label(if active_q > 0 {
                                format!("Queue Restart ({})", release.tag_name)
                            } else {
                                format!("Install {} & Restart", release.tag_name)
                            })
                            .on_click(move |_, window, cx| {
                                v_inst.update(cx, |app, cx| {
                                    app.apply_self_update_and_restart(window, cx);
                                });
                            })
                    }),
            );
        Some(animate_pop_in(
            "su-banner-anim",
            self.state.effective_reduced_motion(),
            banner,
        ))
    }

    pub(super) fn render_cleanup_banner(
        &self,
        view: &Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        if self.state.screen == Screen::Library {
            return None;
        }
        let (app_name, entries) = self.state.cleanup_preview.as_ref()?;
        if entries.is_empty() {
            return None;
        }
        let total_mb = entries.iter().map(|e| e.size_bytes).sum::<u64>() as f64 / (1024.0 * 1024.0);
        let safe_selected = entries.iter().filter(|e| e.can_delete()).count();
        let selected_mb = entries
            .iter()
            .filter(|e| e.can_delete())
            .map(|e| e.size_bytes)
            .sum::<u64>() as f64
            / (1024.0 * 1024.0);
        let v_del = view.clone();
        let v_lib = view.clone();
        let v_dis = view.clone();
        let banner = h_flex()
            .justify_between()
            .items_center()
            .flex_wrap()
            .gap_2()
            .px_4()
            .py_2p5()
            .rounded(px(10.0))
            .bg(cx.theme().warning.opacity(0.14))
            .border_1()
            .border_color(cx.theme().warning.opacity(0.45))
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .child(format!(
                        "Clean Uninstall ({app_name}): {} folder(s) scanned ({total_mb:.2} MB) • {safe_selected} safe/selected ({selected_mb:.2} MB)",
                        entries.len(),
                    )),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("gl-clean-dismiss")
                            .ghost()
                            .xsmall()
                            .label("Dismiss")
                            .on_click(move |_, _, cx| {
                                v_dis.update(cx, |app, cx| {
                                    app.state.cleanup_preview = None;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("gl-clean-library")
                            .outline()
                            .xsmall()
                            .label("Review & Choose")
                            .on_click(move |_, _, cx| {
                                v_lib.update(cx, |app, cx| {
                                    app.navigate(Screen::Library, cx);
                                });
                            }),
                    )
                    .when(safe_selected > 0, |b| {
                        b.child(
                            Button::new("gl-clean-delete")
                                .danger()
                                .xsmall()
                                .icon(IconName::Trash)
                                .label(format!("Delete Selected ({safe_selected})"))
                                .on_click(move |_, window, cx| {
                                    v_del.update(cx, |app, cx| {
                                        app.delete_previewed_leftovers(window, cx);
                                    });
                                }),
                        )
                    }),
            );
        Some(animate_pop_in(
            "cleanup-banner-anim",
            self.state.effective_reduced_motion(),
            banner,
        ))
    }

    pub(super) fn shortcut_overlay_visible(&self) -> bool {
        let key = self.state.settings.shortcut_overlay_key.trim();
        if key.eq_ignore_ascii_case("off") {
            return false;
        }
        self.state.shortcut_overlay_active || key.eq_ignore_ascii_case("always")
    }

    pub(super) fn render_donation_banner(
        &self,
        view: &Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        if self.state.screen == Screen::About
            || self.state.donation_banner_dismissed_session
            || !self.state.settings.should_show_donation_banner(Utc::now())
        {
            return None;
        }
        let v_donate = view.clone();
        let v_dismiss = view.clone();
        let v_never = view.clone();
        let banner = h_flex()
            .flex_shrink_0()
            .justify_between()
            .items_center()
            .flex_wrap()
            .gap_3()
            .px_4()
            .py_2p5()
            .rounded(px(10.0))
            .bg(cx.theme().primary.opacity(0.08))
            .border_1()
            .border_color(cx.theme().primary.opacity(0.28))
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(260.0))
                    .gap_2p5()
                    .items_center()
                    .child(
                        Icon::new(IconName::Heart)
                            .small()
                            .text_color(cx.theme().primary),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(self.state.t("donation-banner-message")),
                    ),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .items_center()
                    .flex_wrap()
                    .child(
                        Button::new("donate-banner-never")
                            .ghost()
                            .xsmall()
                            .label(self.state.t("donation-banner-never"))
                            .on_click(move |_, _, cx| {
                                v_never.update(cx, |app, cx| {
                                    app.state.settings.donation_reminder_disabled = true;
                                    app.state.donation_banner_dismissed_session = true;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("donate-banner-dismiss")
                            .outline()
                            .xsmall()
                            .label(self.state.t("donation-banner-dismiss"))
                            .on_click(move |_, _, cx| {
                                v_dismiss.update(cx, |app, cx| {
                                    app.state.settings.donation_reminder_last_dismissed =
                                        Some(Utc::now().to_rfc3339());
                                    app.state.donation_banner_dismissed_session = true;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("donate-banner-cta")
                            .primary()
                            .xsmall()
                            .icon(IconName::Heart)
                            .label(self.state.t("donation-banner-donate"))
                            .on_click(move |_, _, cx| {
                                v_donate.update(cx, |app, cx| {
                                    app.state.donation_banner_dismissed_session = true;
                                    app.navigate(Screen::About, cx);
                                });
                            }),
                    ),
            );
        Some(animate_pop_in(
            "donation-banner-anim",
            self.state.effective_reduced_motion(),
            banner,
        ))
    }

    pub(super) fn render_shortcut_overlay(&self, cx: &App) -> Option<AnyElement> {
        if !self.shortcut_overlay_visible() || self.state.command_palette_open {
            return None;
        }
        let sc = &self.state.settings.shortcuts;
        let hold_label = format_overlay_hold_key(&self.state.settings.shortcut_overlay_key);
        let items: Vec<(String, String)> = vec![
            (
                KeyboardShortcuts::format_display(&sc.command_palette),
                self.state.t("sc-hud-palette"),
            ),
            (
                KeyboardShortcuts::format_display(&sc.focus_search),
                self.state.t("sc-hud-search"),
            ),
            (
                KeyboardShortcuts::format_display(&sc.toggle_sidebar),
                self.state.t("sc-hud-sidebar"),
            ),
            (
                KeyboardShortcuts::format_display(&sc.refresh),
                self.state.t("sc-hud-refresh"),
            ),
            (
                KeyboardShortcuts::format_display(&sc.navigate_back),
                self.state.t("sc-hud-back"),
            ),
            ("Ctrl+1–0".to_string(), self.state.t("sc-hud-screens")),
            ("Ctrl+L".to_string(), self.state.t("sc-hud-logs")),
            ("F5".to_string(), self.state.t("sc-hud-refresh")),
            ("Esc".to_string(), self.state.t("sc-hud-close")),
        ];
        let hud = div()
            .id("shortcut-overlay-hud")
            .absolute()
            .bottom(px(16.0))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                v_flex()
                    .max_w(px(920.0))
                    .gap_2()
                    .px_4()
                    .py_3()
                    .rounded(px(12.0))
                    .bg(cx.theme().popover.opacity(0.96))
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.45))
                    .shadow_lg()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(cx.theme().primary)
                                    .child(self.state.t("sc-hud-title")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.state.tf(
                                        "sc-hud-hold-hint",
                                        &[(
                                            "key",
                                            altair_core::FluentValue::from(hold_label.as_str()),
                                        )],
                                    )),
                            ),
                    )
                    .child(h_flex().flex_wrap().gap_x_3().gap_y_1p5().children(
                        items.into_iter().map(|(key, label)| {
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(shortcut_keycap_pill(&key, cx))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().foreground)
                                        .child(label),
                                )
                        }),
                    )),
            );
        Some(hud.into_any_element())
    }
}

pub(crate) fn format_overlay_hold_key(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "ctrl" | "control" => "Ctrl".to_string(),
        "alt" => "Alt".to_string(),
        "shift" => "Shift".to_string(),
        "always" => "Always".to_string(),
        "off" => "Off".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

fn shortcut_keycap_pill(key: &str, cx: &App) -> Div {
    div()
        .flex_shrink_0()
        .px_1p5()
        .py_0p5()
        .rounded(px(4.0))
        .bg(cx.theme().primary.opacity(0.16))
        .border_1()
        .border_color(cx.theme().primary.opacity(0.45))
        .text_color(cx.theme().primary)
        .text_xs()
        .font_semibold()
        .line_height(relative(1.0))
        .child(key.to_string())
}

#[derive(Clone)]
struct AltairSidebarItem {
    item: SidebarMenuItem,
    collapsed: bool,
    collapsed_dot: Option<Hsla>,
}

impl gpui_kit::base::component_traits::Collapsible for AltairSidebarItem {
    fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self.item = self.item.collapsed(collapsed);
        self
    }
}

impl SidebarItem for AltairSidebarItem {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let rendered = SidebarItem::render(self.item, id, window, cx).into_any_element();
        if self.collapsed
            && let Some(dot_color) = self.collapsed_dot
        {
            div()
                .relative()
                .w_full()
                .child(rendered)
                .child(
                    div()
                        .absolute()
                        .top(px(5.0))
                        .right(px(6.0))
                        .size(px(9.0))
                        .rounded_full()
                        .bg(dot_color)
                        .border_1()
                        .border_color(cx.theme().sidebar),
                )
                .into_any_element()
        } else {
            rendered
        }
    }
}

#[derive(Clone)]
struct AltairSidebarMenu {
    items: Vec<AltairSidebarItem>,
    collapsed: bool,
}

impl AltairSidebarMenu {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            collapsed: false,
        }
    }

    fn child(mut self, item: AltairSidebarItem) -> Self {
        self.items.push(item);
        self
    }
}

impl gpui_kit::base::component_traits::Collapsible for AltairSidebarMenu {
    fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

impl SidebarItem for AltairSidebarMenu {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        use gpui_kit::base::component_traits::Collapsible as _;
        let base_id = id.into();
        v_flex().id(base_id.clone()).gap_2().w_full().children(
            self.items.into_iter().enumerate().map(|(ix, item)| {
                let item_id = SharedString::from(format!("{base_id}-{ix}"));
                item.collapsed(self.collapsed)
                    .render(item_id, window, cx)
                    .into_any_element()
            }),
        )
    }
}

#[derive(Clone)]
enum TitleBarUpdateAction {
    Deferred { tag: String, active: usize },
    Restart { tag: String, active: usize },
    Downloading { tag: String, percent: f32 },
    Download(Box<SelfUpdateRelease>),
}
