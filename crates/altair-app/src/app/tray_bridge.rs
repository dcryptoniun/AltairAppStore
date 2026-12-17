use super::*;

impl AltairApp {
    /// Recomputes and publishes the dynamic colored badge dot + tooltip onto the System Tray icon.
    pub fn sync_tray_status(&self) {
        let active_queue = self
            .state
            .queue
            .iter()
            .filter(|t| t.status.is_active())
            .count();
        let failed_count = self.state.failed_tasks().len();
        let upd_count = self.state.actionable_updates().len();

        let status = if active_queue > 0 {
            TrayBadgeStatus::Updating {
                active: active_queue,
            }
        } else if self.state.queue_paused || !self.state.guard_status.is_clear() {
            TrayBadgeStatus::Paused
        } else if failed_count > 0 {
            TrayBadgeStatus::Error(failed_count)
        } else if upd_count > 0 {
            TrayBadgeStatus::UpdatesAvailable(upd_count)
        } else {
            TrayBadgeStatus::Idle
        };
        self.tray
            .set_status(status, self.state.settings.show_tray_status_badges);
    }

    /// Displays an in-app toast in Altair's jitter-free overlay and arms auto-dismiss timing
    /// when `in_app_notifications` is enabled.
    pub fn push_toast(
        &mut self,
        title: Option<&str>,
        message: impl Into<String>,
        level: Option<ToastLevel>,
        cx: &mut Context<Self>,
    ) {
        if !self.state.settings.in_app_notifications {
            return;
        }
        let msg = message.into();
        let resolved_level = level.unwrap_or_else(|| infer_toast_level(title, &msg));
        let dur = self.state.settings.sanitized_notification_duration();
        push_toast_item(
            &mut self.state.toasts,
            &mut self.state.next_toast_id,
            title.map(str::to_string),
            msg,
            resolved_level,
            dur,
            std::time::Instant::now(),
        );
        self.ensure_toast_timer(cx);
        cx.notify();
    }

    fn ensure_toast_timer(&mut self, cx: &mut Context<Self>) {
        if self.toast_timer_running || self.state.toasts.is_empty() {
            return;
        }
        self.toast_timer_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(450))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| {
                        let changed =
                            prune_expired_toasts(&mut app.state.toasts, std::time::Instant::now());
                        if changed {
                            cx.notify();
                        }
                        if app.state.toasts.is_empty() {
                            app.toast_timer_running = false;
                            false
                        } else {
                            true
                        }
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    /// Shows an in-app toast when Altair is open in the foreground, or a clickable Windows notification when in the background.
    pub fn notify_user(&mut self, title: &str, message: &str, cx: &mut Context<Self>) {
        self.notify_user_for(title, message, NotificationTarget::Home, cx);
    }

    /// Shows an in-app toast or a clickable Windows notification targeting a specific screen when activated.
    pub fn notify_user_for(
        &mut self,
        title: &str,
        message: &str,
        target: NotificationTarget,
        cx: &mut Context<Self>,
    ) {
        let in_foreground = self
            .main_hwnd
            .map(crate::tray::is_window_open_and_foreground)
            .unwrap_or(false);
        if in_foreground {
            if self.state.settings.in_app_notifications {
                self.push_toast(Some(title), message, None, cx);
            }
        } else if self.state.settings.desktop_notifications
            && !crate::notifications::show_windows_toast_for(title, message, target)
        {
            self.tray.show_notification(title, message);
        }
    }

    /// Sends a sample notification immediately when testing notification settings or placement.
    pub fn send_test_notification(&mut self, cx: &mut Context<Self>) {
        let msg = format!(
            "Preview toast active at {}.",
            self.state.settings.notification_placement.display_label()
        );
        if !self.state.settings.in_app_notifications && !self.state.settings.desktop_notifications {
            self.set_status_banner(
                "Both Desktop and In-App notifications are currently disabled.",
                cx,
            );
            return;
        }
        if self.state.settings.in_app_notifications {
            self.push_toast(
                Some("Altair App Store"),
                msg.clone(),
                Some(ToastLevel::Success),
                cx,
            );
        }
        if self.state.settings.desktop_notifications
            && !crate::notifications::show_windows_toast_for(
                "Altair App Store",
                &msg,
                NotificationTarget::Home,
            )
        {
            self.tray.show_notification("Altair App Store", &msg);
        }
    }

    /// Hides the main window silently into the Windows System Tray while saving its placement.
    pub fn hide_to_tray(&mut self, window: &mut Window) {
        self.capture_window_placement(window);
        self.state.save_settings();
        if let Some(hwnd) = self.main_hwnd {
            crate::tray::hide_main_window(hwnd);
        } else {
            window.minimize_window();
        }
    }

    /// Restores and activates the main window from the Windows System Tray in its saved mode.
    pub fn restore_from_tray(&mut self, cx: &mut Context<Self>) {
        let saved_mode = self
            .state
            .settings
            .window_placement
            .map(|w| w.mode)
            .unwrap_or_default();
        if let Some(hwnd) = self.main_hwnd {
            crate::tray::restore_main_window(hwnd, saved_mode);
        }
        let _ = self.window_handle.update(cx, |_, window, _cx| {
            window.activate_window();
        });
        cx.notify();
    }

    /// Exits Altair cleanly after shutting down the system tray icon.
    pub fn quit_app(&mut self, cx: &mut Context<Self>) {
        self.quitting = true;
        self.tray.shutdown();
        cx.quit();
    }
}
