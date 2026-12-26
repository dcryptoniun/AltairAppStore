use super::*;

impl AltairApp {
    pub(super) fn attach_global_modals(&self, root: Div, view: Entity<Self>, cx: &App) -> Div {
        root
            // Pre-Uninstall Confirmation Modal (Restore Point, Silent Fallback, Dry Run, Shared Runtime Warnings)
            .when_some(self.state.uninstall_confirm_prompt.as_ref(), |this, prompt| {
                let count = prompt.targets.len();
                let total_mb = prompt.total_size_kb as f64 / 1024.0;
                let title = if prompt.force_uninstall {
                    format!("Force Uninstall ({count} app{})", if count == 1 { "" } else { "s" })
                } else if count == 1 {
                    format!("Uninstall {}", prompt.targets[0].name)
                } else {
                    format!("Deep Uninstall {count} Selected Apps")
                };
                let app_names = prompt
                    .targets
                    .iter()
                    .take(6)
                    .map(|t| t.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                let extra_count = prompt.targets.len().saturating_sub(6);
                let shared_warn = (!prompt.shared_runtime_names.is_empty()).then(|| {
                    format!(
                        "Shared system runtime warning: {} — other apps may depend on this package.",
                        prompt.shared_runtime_names.join(", ")
                    )
                });
                let noremove_warn = (!prompt.no_remove_names.is_empty()).then(|| {
                    format!(
                        "Protected (NoRemove=1): {} — registry entry is marked non-removable.",
                        prompt.no_remove_names.join(", ")
                    )
                });
                let v_cancel = view.clone();
                let v_cancel_btn = view.clone();
                let v_confirm = view.clone();
                let v_t1 = view.clone();
                let v_t2 = view.clone();
                let v_t3 = view.clone();
                let v_t4 = view.clone();
                let v_t5 = view.clone();
                let create_rp = prompt.create_restore_point;
                let silent_fb = prompt.silent_with_interactive_fallback;
                let close_proc = prompt.close_running_processes;
                let scan_left = prompt.scan_leftovers;
                let dry_run = prompt.dry_run;
                let force_mode = prompt.force_uninstall;
                let render_opt = |id: &'static str, label: &'static str, checked: bool, v: Entity<AltairApp>, f: fn(&mut crate::state::UninstallConfirmPrompt)| {
                    h_flex()
                        .id(id)
                        .justify_between()
                        .items_center()
                        .px_3()
                        .py_2()
                        .rounded(px(8.0))
                        .bg(cx.theme().secondary.opacity(0.6))
                        .border_1()
                        .border_color(if checked { cx.theme().accent.opacity(0.45) } else { cx.theme().border })
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            v.update(cx, |app, cx| {
                                if let Some(p) = app.state.uninstall_confirm_prompt.as_mut() {
                                    f(p);
                                    cx.notify();
                                }
                            });
                        })
                        .child(div().text_xs().font_medium().text_color(cx.theme().foreground).child(label))
                        .child(Icon::new(if checked { IconName::Check } else { IconName::Square }).small())
                };

                this.child(
                    div()
                        .id("uninstall-confirm-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.state.uninstall_confirm_prompt = None;
                                cx.notify();
                            });
                        })
                        .child(animate_pop_in(
                            "uninstall-confirm-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("uninstall-confirm-card")
                                .w(px(520.0))
                                .max_w_full()
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().danger.opacity(0.5))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(Icon::new(IconName::Trash).small())
                                                .child(div().text_base().font_bold().text_color(cx.theme().foreground).child(title)),
                                        )
                                        .when(total_mb > 0.1, |h| {
                                            h.child(crate::components::badge_pill(
                                                &format!("~{total_mb:.1} MB"),
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if extra_count > 0 {
                                            format!("{app_names} (+{extra_count} more)")
                                        } else {
                                            app_names
                                        }),
                                )
                                .when_some(shared_warn, |this, msg| {
                                    this.child(
                                        div()
                                            .p_2p5()
                                            .rounded(px(8.0))
                                            .bg(cx.theme().warning.opacity(0.14))
                                            .border_1()
                                            .border_color(cx.theme().warning.opacity(0.5))
                                            .text_xs()
                                            .text_color(cx.theme().warning)
                                            .child(msg),
                                    )
                                })
                                .when_some(noremove_warn, |this, msg| {
                                    this.child(
                                        div()
                                            .p_2p5()
                                            .rounded(px(8.0))
                                            .bg(cx.theme().danger.opacity(0.14))
                                            .border_1()
                                            .border_color(cx.theme().danger.opacity(0.5))
                                            .text_xs()
                                            .text_color(cx.theme().danger)
                                            .child(msg),
                                    )
                                })
                                .child(
                                    v_flex()
                                        .gap_1p5()
                                        .child(render_opt("uc-rp", "Create Windows System Restore Point", create_rp, v_t1, |p| p.create_restore_point = !p.create_restore_point))
                                        .when(!force_mode, |v| {
                                            v.child(render_opt("uc-silent", "Uninstall silently (fallback to interactive if needed)", silent_fb, v_t2, |p| p.silent_with_interactive_fallback = !p.silent_with_interactive_fallback))
                                                .child(render_opt("uc-close", "Close running app processes automatically", close_proc, v_t3, |p| p.close_running_processes = !p.close_running_processes))
                                                .child(render_opt("uc-scan", "Scan for leftovers after uninstall", scan_left, v_t4, |p| p.scan_leftovers = !p.scan_leftovers))
                                        })
                                        .child(render_opt("uc-dry", "Simulate / Dry Run only (no files deleted)", dry_run, v_t5, |p| p.dry_run = !p.dry_run)),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("uc-cancel")
                                                .outline()
                                                .small()
                                                .label("Cancel")
                                                .on_click(move |_, _, cx| {
                                                    v_cancel_btn.update(cx, |app, cx| {
                                                        app.state.uninstall_confirm_prompt = None;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("uc-confirm")
                                                .when(!dry_run, |b| b.danger())
                                                .when(dry_run, |b| b.primary())
                                                .small()
                                                .icon(if dry_run { IconName::ScanSearch } else { IconName::Trash })
                                                .label(if dry_run {
                                                    "Run Dry-Run Scan"
                                                } else if force_mode {
                                                    "Scan & Force Remove"
                                                } else {
                                                    "Start Uninstall"
                                                })
                                                .on_click(move |_, window, cx| {
                                                    v_confirm.update(cx, |app, cx| {
                                                        app.confirm_uninstall_modal(window, cx);
                                                    });
                                                }),
                                        ),
                                ),
                        )),
                )
            })
            // Running-App Conflict Modal before manual Update/Uninstall
            .when_some(self.state.running_conflict_prompt.as_ref(), |this, prompt| {
                let proc_list = if prompt.process_names.is_empty() {
                    prompt.app_name.clone()
                } else {
                    prompt.process_names.join(", ")
                };
                let app_name = prompt.app_name.clone();
                let verb = prompt.kind.label().to_lowercase();
                let v_cancel = view.clone();
                let v_anyway = view.clone();
                let v_close_go = view.clone();
                this.child(
                    div()
                        .id("running-conflict-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.resolve_running_app_prompt(false, false, cx);
                            });
                        })
                        .child(animate_pop_in(
                            "running-conflict-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("running-conflict-card")
                                .w(px(480.0))
                                .max_w_full()
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().warning.opacity(0.6))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(Icon::new(IconName::TriangleAlert).small())
                                        .child(
                                            div()
                                                .text_base()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(format!("{app_name} is Currently Running")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "Active process detected ({proc_list}). Some installers hang or fail while the app is open. Would you like Altair to close it before continuing the {verb}?"
                                        )),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child({
                                            let v = view.clone();
                                            Button::new("rcp-cancel")
                                                .ghost()
                                                .small()
                                                .label("Cancel")
                                                .on_click(move |_, _, cx| {
                                                    v.update(cx, |app, cx| {
                                                        app.resolve_running_app_prompt(
                                                            false, false, cx,
                                                        );
                                                    });
                                                })
                                        })
                                        .child(
                                            Button::new("rcp-anyway")
                                                .outline()
                                                .small()
                                                .label("Continue Anyway")
                                                .on_click(move |_, _, cx| {
                                                    v_anyway.update(cx, |app, cx| {
                                                        app.resolve_running_app_prompt(
                                                            false, true, cx,
                                                        );
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("rcp-close-update")
                                                .primary()
                                                .small()
                                                .label("Close App & Continue")
                                                .on_click(move |_, _, cx| {
                                                    v_close_go.update(cx, |app, cx| {
                                                        app.resolve_running_app_prompt(
                                                            true, true, cx,
                                                        );
                                                    });
                                                }),
                                        ),
                                ),
                        )),
                )
            })
            // Startup Entry Delete Confirmation Modal
            .when_some(self.state.confirm_delete_startup.clone(), |this, entry| {
                let name = entry.name.clone();
                let loc = entry.location.display_label().to_string();
                let cmd = entry.command.clone();
                let needs_uac = entry.requires_admin() && !altair_pm::is_running_elevated();
                let is_folder = matches!(
                    entry.location,
                    altair_pm::StartupLocation::UserStartupFolder
                        | altair_pm::StartupLocation::CommonStartupFolder
                );
                let v_cancel = view.clone();
                let v_cancel_btn = view.clone();
                let v_confirm = view.clone();
                this.child(
                    div()
                        .id("startup-del-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.state.confirm_delete_startup = None;
                                cx.notify();
                            });
                        })
                        .child(animate_pop_in(
                            "startup-del-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("startup-del-card")
                                .w(px(480.0))
                                .max_w_full()
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().danger.opacity(0.6))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(Icon::new(IconName::Trash).small())
                                        .child(
                                            div()
                                                .text_base()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(format!("Remove Startup Entry '{name}'?")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_folder {
                                            format!(
                                                "Moves shortcut from {loc} to the Windows Recycle Bin and clears StartupApproved state."
                                            )
                                        } else {
                                            format!(
                                                "Permanently removes this startup registration from {loc}. This only stops auto-start; the application itself stays installed."
                                            )
                                        }),
                                )
                                .when(needs_uac, |b| {
                                    b.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().warning)
                                            .child("Machine-scope item — Altair will prompt once for Administrator approval (UAC)."),
                                    )
                                })
                                .child(
                                    div()
                                        .p_2()
                                        .rounded(px(8.0))
                                        .bg(cx.theme().secondary)
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(cmd),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("st-del-cancel")
                                                .ghost()
                                                .small()
                                                .label("Cancel")
                                                .on_click(move |_, _, cx| {
                                                    v_cancel_btn.update(cx, |app, cx| {
                                                        app.state.confirm_delete_startup = None;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("st-del-confirm")
                                                .danger()
                                                .small()
                                                .icon(IconName::Trash)
                                                .label("Remove Entry")
                                                .on_click(move |_, _, cx| {
                                                    v_confirm.update(cx, |app, cx| {
                                                        app.confirm_delete_startup_entry(cx);
                                                    });
                                                }),
                                        ),
                                ),
                        )),
                )
            })
            // Batch Startup Cleanup Confirmation Modal
            .when_some(self.state.confirm_delete_startup_batch.as_ref(), |this, (title, entries)| {
                let title_str = title.clone();
                let total_cnt = entries.len();
                let uac_cnt = entries
                    .iter()
                    .filter(|e| e.requires_admin() && !altair_pm::is_running_elevated())
                    .count();
                let preview_rows: Vec<(String, String, String)> = entries
                    .iter()
                    .take(8)
                    .map(|e| {
                        (
                            e.name.clone(),
                            e.location.short_badge().to_string(),
                            e.command.clone(),
                        )
                    })
                    .collect();
                let extra_cnt = total_cnt.saturating_sub(preview_rows.len());
                let v_cancel = view.clone();
                let v_cancel_btn = view.clone();
                let v_confirm = view.clone();
                this.child(
                    div()
                        .id("startup-batch-del-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.state.confirm_delete_startup_batch = None;
                                cx.notify();
                            });
                        })
                        .child(animate_pop_in(
                            "startup-batch-del-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("startup-batch-del-card")
                                .w(px(560.0))
                                .max_w_full()
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().danger.opacity(0.6))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(Icon::new(IconName::Trash).small())
                                        .child(
                                            div()
                                                .text_base()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(title_str),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Startup folder shortcuts move safely to the Windows Recycle Bin, and orphaned Registry / Task Scheduler registrations plus StartupApproved markers are removed cleanly. Installed apps and Protected OS/MSIX tasks are untouched."),
                                )
                                .when(uac_cnt > 0, |b| {
                                    b.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().warning)
                                            .child(format!(
                                                "{uac_cnt} entry/entries are Machine-scope (HKLM / System Tasks) — Altair will request one batched UAC prompt."
                                            )),
                                    )
                                })
                                .child(
                                    v_flex()
                                        .gap_1p5()
                                        .p_2p5()
                                        .rounded(px(8.0))
                                        .bg(cx.theme().secondary)
                                        .children(preview_rows.into_iter().map(|(nm, loc, cmd)| {
                                            v_flex()
                                                .gap_0p5()
                                                .child(
                                                    h_flex()
                                                        .gap_1p5()
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .child(nm),
                                                        )
                                                        .child(crate::components::badge_pill(
                                                            &loc,
                                                            cx.theme().muted_foreground,
                                                            cx.theme().popover,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate()
                                                        .child(cmd),
                                                )
                                        }))
                                        .when(extra_cnt > 0, |b| {
                                            b.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(format!("...and {extra_cnt} more entry/entries")),
                                            )
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("st-batch-del-cancel")
                                                .outline()
                                                .small()
                                                .label("Cancel")
                                                .on_click(move |_, _, cx| {
                                                    v_cancel_btn.update(cx, |app, cx| {
                                                        app.state.confirm_delete_startup_batch = None;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("st-batch-del-confirm")
                                                .danger()
                                                .small()
                                                .icon(IconName::Trash)
                                                .label(format!("Remove {total_cnt} Entry(s)"))
                                                .on_click(move |_, _, cx| {
                                                    v_confirm.update(cx, |app, cx| {
                                                        app.confirm_delete_startup_batch_entries(cx);
                                                    });
                                                }),
                                        ),
                                ),
                        )),
                )
            })
            // Bulk Update Plan Preview Modal (P1-3.6)
            .when_some(self.state.pending_update_plan.as_ref(), |this, plan| {
                let selected_count = plan.iter().filter(|e| e.selected).count();
                let uac_count = plan.iter().filter(|e| e.selected && e.expects_uac).count();
                let running_count = plan.iter().filter(|e| e.selected && e.is_running).count();
                let host_count = plan
                    .iter()
                    .filter(|e| e.selected && e.host_change.is_some())
                    .count();
                let v_cancel = view.clone();
                let v_all = view.clone();
                let v_skip_run = view.clone();
                let v_close_run = view.clone();
                let v_confirm = view.clone();
                let reduced = self.state.effective_reduced_motion();

                this.child(
                    div()
                        .id("update-plan-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.state.pending_update_plan = None;
                                cx.notify();
                            });
                        })
                        .child(animate_pop_in(
                            "update-plan-anim",
                            reduced,
                            v_flex()
                                .id("update-plan-card")
                                .w(px(680.0))
                                .max_w_full()
                                .max_h(px(620.0))
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(Icon::new(IconName::ArrowUp).small())
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(format!(
                                                            "Review Update Plan ({selected_count} of {})",
                                                            plan.len()
                                                        )),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .child(badge_pill(
                                                    &if uac_count > 0 {
                                                        format!("{uac_count} UAC Admin")
                                                    } else {
                                                        "No UAC Required".to_string()
                                                    },
                                                    if uac_count > 0 {
                                                        cx.theme().warning
                                                    } else {
                                                        cx.theme().success
                                                    },
                                                    cx.theme().secondary,
                                                ))
                                                .when(running_count > 0, |b| {
                                                    b.child(badge_pill(
                                                        &format!("{running_count} Running"),
                                                        cx.theme().warning,
                                                        cx.theme().warning.opacity(0.16),
                                                    ))
                                                })
                                                .when(host_count > 0, |b| {
                                                    b.child(badge_pill(
                                                        &format!("{host_count} Host Changed"),
                                                        cx.theme().danger,
                                                        cx.theme().danger.opacity(0.16),
                                                    ))
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Review scopes, UAC expectations, running apps, and installer host changes before queueing. Deselect any app you want to skip."),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_h(px(120.0))
                                        .max_h(px(360.0))
                                        .overflow_y_scrollbar()
                                        .gap_1p5()
                                        .children(plan.iter().enumerate().map(|(idx, entry)| {
                                            let v_chk = view.clone();
                                            let scope_lbl = match entry.scope {
                                                Some(InstallScope::Machine) => "Machine",
                                                Some(InstallScope::User) => "User",
                                                None => "Default",
                                            };
                                            let row_hover_border = cx.theme().primary.opacity(0.45);
                                            div()
                                                .id(SharedString::from(format!("upd-plan-row-{idx}")))
                                                .p_2p5()
                                                .rounded(px(8.0))
                                                .bg(cx.theme().secondary.opacity(if entry.selected { 1.0 } else { 0.45 }))
                                                .border_1()
                                                .border_color(if entry.special_note.is_some() || entry.host_change.is_some() {
                                                    cx.theme().warning.opacity(0.45)
                                                } else {
                                                    cx.theme().border
                                                })
                                                .hover(move |s| s.border_color(row_hover_border))
                                                .child(
                                                    h_flex()
                                                        .gap_2p5()
                                                        .items_start()
                                                        .child(
                                                            Checkbox::new(SharedString::from(format!(
                                                                "upd-plan-chk-{idx}"
                                                            )))
                                                            .checked(entry.selected)
                                                            .on_click(move |val, _, cx| {
                                                                let checked = *val;
                                                                v_chk.update(cx, |app, cx| {
                                                                    if let Some(list) = app.state.pending_update_plan.as_mut()
                                                                        && let Some(row) = list.get_mut(idx)
                                                                    {
                                                                        row.selected = checked;
                                                                    }
                                                                    cx.notify();
                                                                });
                                                            }),
                                                        )
                                                        .child(
                                                            v_flex()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .gap_1()
                                                                .child(
                                                                    h_flex()
                                                                        .gap_1p5()
                                                                        .items_center()
                                                                        .flex_wrap()
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .font_semibold()
                                                                                .text_color(cx.theme().foreground)
                                                                                .child(entry.app_name.clone()),
                                                                        )
                                                                        .child(badge_pill(
                                                                            &format!(
                                                                                "{} -> {}",
                                                                                entry.installed_version,
                                                                                entry.available_version
                                                                            ),
                                                                            cx.theme().primary,
                                                                            cx.theme().primary.opacity(0.14),
                                                                        ))
                                                                        .child(badge_pill(
                                                                            entry.source.display_name(),
                                                                            cx.theme().muted_foreground,
                                                                            cx.theme().popover,
                                                                        ))
                                                                        .when(entry.update_source != entry.source, |b| {
                                                                            b.child(badge_pill(
                                                                                &format!("Update via {}", entry.update_source.display_name()),
                                                                                cx.theme().primary,
                                                                                cx.theme().primary.opacity(0.14),
                                                                            ))
                                                                        })
                                                                        .child(badge_pill(
                                                                            scope_lbl,
                                                                            cx.theme().muted_foreground,
                                                                            cx.theme().popover,
                                                                        ))
                                                                        .when(entry.expects_uac, |b| {
                                                                            b.child(badge_pill(
                                                                                "UAC Admin",
                                                                                cx.theme().warning,
                                                                                cx.theme().warning.opacity(0.16),
                                                                            ))
                                                                        })
                                                                        .when(entry.is_running, |b| {
                                                                            b.child(badge_pill(
                                                                                "Running",
                                                                                cx.theme().warning,
                                                                                cx.theme().warning.opacity(0.16),
                                                                            ))
                                                                        })
                                                                        .when_some(entry.host_change.as_ref(), |b, hc| {
                                                                            b.child(badge_pill(
                                                                                &format!("Host: {} -> {}", hc.old_host, hc.new_host),
                                                                                cx.theme().danger,
                                                                                cx.theme().danger.opacity(0.16),
                                                                            ))
                                                                        })
                                                                        .when(entry.location_locked, |b| {
                                                                            b.child(badge_pill(
                                                                                "Location Locked",
                                                                                cx.theme().success,
                                                                                cx.theme().success.opacity(0.16),
                                                                            ))
                                                                        })
                                                                        .when(entry.location_preserved && !entry.location_locked, |b| {
                                                                            b.child(badge_pill(
                                                                                "Location Preserved",
                                                                                cx.theme().accent,
                                                                                cx.theme().accent.opacity(0.14),
                                                                            ))
                                                                        }),
                                                                )
                                                                .when_some(entry.target_location.as_ref(), |b, loc| {
                                                                    b.child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(cx.theme().muted_foreground)
                                                                            .truncate()
                                                                            .child(format!("Target folder: {loc}")),
                                                                    )
                                                                })
                                                                .when_some(entry.special_note.as_ref(), |b, note| {
                                                                    b.child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(cx.theme().warning)
                                                                            .child(note.clone()),
                                                                    )
                                                                }),
                                                        ),
                                                )
                                        })),
                                )
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .child(
                                                    Button::new("upd-plan-sel-all")
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Select All")
                                                        .on_click(move |_, _, cx| {
                                                            v_all.update(cx, |app, cx| {
                                                                if let Some(list) = app.state.pending_update_plan.as_mut() {
                                                                    for row in list {
                                                                        row.selected = true;
                                                                    }
                                                                }
                                                                cx.notify();
                                                            });
                                                        }),
                                                )
                                                .when(running_count > 0, |b| {
                                                    b.child(
                                                        Button::new("upd-plan-skip-run")
                                                            .ghost()
                                                            .xsmall()
                                                            .label("Skip Running")
                                                            .on_click(move |_, _, cx| {
                                                                v_skip_run.update(cx, |app, cx| {
                                                                    if let Some(list) = app.state.pending_update_plan.as_mut() {
                                                                        for row in list {
                                                                            if row.is_running {
                                                                                row.selected = false;
                                                                            }
                                                                        }
                                                                    }
                                                                    cx.notify();
                                                                });
                                                            }),
                                                    )
                                                }),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .child({
                                                    let v_close = view.clone();
                                                    Button::new("upd-plan-cancel")
                                                        .ghost()
                                                        .small()
                                                        .label("Cancel")
                                                        .on_click(move |_, _, cx| {
                                                            v_close.update(cx, |app, cx| {
                                                                app.state.pending_update_plan = None;
                                                                cx.notify();
                                                            });
                                                        })
                                                })
                                                .when(running_count > 0, |b| {
                                                    b.child(
                                                        Button::new("upd-plan-close-run")
                                                            .danger()
                                                            .small()
                                                            .disabled(selected_count == 0)
                                                            .icon(IconName::Power)
                                                            .label(format!(
                                                                "Close Running & Confirm ({selected_count})"
                                                            ))
                                                            .on_click(move |_, _, cx| {
                                                                v_close_run.update(cx, |app, cx| {
                                                                    app.confirm_update_plan_closing_running(cx);
                                                                });
                                                            }),
                                                    )
                                                })
                                                .child(
                                                    Button::new("upd-plan-confirm")
                                                        .primary()
                                                        .small()
                                                        .disabled(selected_count == 0)
                                                        .icon(IconName::ArrowUp)
                                                        .label(format!("Confirm & Queue ({selected_count})"))
                                                        .on_click(move |_, window, cx| {
                                                            v_confirm.update(cx, |app, cx| {
                                                                app.confirm_update_plan(window, cx);
                                                            });
                                                        }),
                                                ),
                                        ),
                                ),
                        )),
                )
            })
            // Global Screenshot Lightbox Modal
            .when_some(self.state.lightbox_media.as_ref(), |this, (urls, idx)| {
                let total = urls.len().max(1);
                let safe_idx = (*idx).min(total - 1);
                let current_src = urls.get(safe_idx).cloned();
                let v_prev = view.clone();
                let v_next = view.clone();
                let v_close = view;
                this.child(
                    div()
                        .id("lightbox-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00D8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_8()
                        .on_click(move |_, _, cx| {
                            v_close.update(cx, |app, cx| {
                                app.state.lightbox_media = None;
                                cx.notify();
                                app.sync_tray_status();
                            });
                        })
                        .child(animate_pop_in(
                            "lightbox-card-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("lightbox-card")
                                .w(px(900.0))
                                .max_w_full()
                                .p_4()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!(
                                                    "Screenshot {} / {}  (Left/Right to navigate, Esc to close)",
                                                    safe_idx + 1,
                                                    total
                                                )),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .child(
                                                    Button::new("lb-prev")
                                                        .outline()
                                                        .xsmall()
                                                        .label("Prev")
                                                        .on_click(move |_, _, cx| {
                                                            v_prev.update(cx, |app, cx| {
                                                                if let Some((u, i)) =
                                                                    &mut app.state.lightbox_media
                                                                    && !u.is_empty()
                                                                {
                                                                    *i = if *i == 0 {
                                                                        u.len() - 1
                                                                    } else {
                                                                        *i - 1
                                                                    };
                                                                }
                                                                cx.notify();
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    Button::new("lb-next")
                                                        .outline()
                                                        .xsmall()
                                                        .label("Next")
                                                        .on_click(move |_, _, cx| {
                                                            v_next.update(cx, |app, cx| {
                                                                if let Some((u, i)) =
                                                                    &mut app.state.lightbox_media
                                                                    && !u.is_empty()
                                                                {
                                                                    *i = (*i + 1) % u.len();
                                                                }
                                                                cx.notify();
                                                            });
                                                        }),
                                                ),
                                        ),
                                )
                                .when_some(current_src, |this, media_src| {
                                    let img_el = match media_src {
                                        MediaSource::File(p) => img(p).w_full().max_h(px(540.0)),
                                        MediaSource::Url(u) => img(u).w_full().max_h(px(540.0)),
                                    };
                                    this.child(
                                        div()
                                            .max_h(px(540.0))
                                            .rounded(px(10.0))
                                            .overflow_hidden()
                                            .bg(rgba(0x0000_00FF))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(img_el),
                                    )
                                }),
                        )),
                )
            })
    }
}
