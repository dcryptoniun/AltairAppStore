use super::*;

impl AltairApp {
    pub(crate) fn close_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.command_palette_open = false;
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(super) fn toggle_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.command_palette_open {
            self.close_command_palette(window, cx);
        } else {
            self.state.command_palette_open = true;
            self.palette_input.focus_handle(cx).focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn handle_modifiers_changed(
        &mut self,
        ev: &ModifiersChangedEvent,
        cx: &mut Context<Self>,
    ) {
        if self.state.capturing_shortcut.is_some() {
            return;
        }
        let next_active = match self
            .state
            .settings
            .shortcut_overlay_key
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "ctrl" | "control" => ev.modifiers.control,
            "alt" => ev.modifiers.alt,
            "shift" => ev.modifiers.shift,
            "always" => true,
            "off" => false,
            _ => return,
        };
        if self.state.shortcut_overlay_active != next_active {
            self.state.shortcut_overlay_active = next_active;
            cx.notify();
        }
    }

    pub(super) fn handle_key_up(&mut self, ev: &KeyUpEvent, cx: &mut Context<Self>) {
        let target = self
            .state
            .settings
            .shortcut_overlay_key
            .trim()
            .to_ascii_lowercase();
        if target == "always" || target == "off" {
            return;
        }
        let released = ev.keystroke.key.to_ascii_lowercase();
        let matches = released == target
            || (target == "ctrl" && released == "control")
            || (target == "control" && released == "ctrl");
        if matches && self.state.shortcut_overlay_active {
            self.state.shortcut_overlay_active = false;
            cx.notify();
        }
    }

    pub(super) fn handle_key_down(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ctrl = ev.keystroke.modifiers.control;
        let shift = ev.keystroke.modifiers.shift;
        let alt = ev.keystroke.modifiers.alt;
        let platform = ev.keystroke.modifiers.platform;
        let function = ev.keystroke.modifiers.function;
        let key = ev.keystroke.key.as_str();

        if let Some((urls, idx)) = self.state.lightbox_media.clone() {
            if key.eq_ignore_ascii_case("escape") {
                self.state.lightbox_media = None;
                cx.notify();
                return;
            } else if key.eq_ignore_ascii_case("left") && !urls.is_empty() {
                let prev = if idx == 0 { urls.len() - 1 } else { idx - 1 };
                self.state.lightbox_media = Some((urls, prev));
                cx.notify();
                return;
            } else if key.eq_ignore_ascii_case("right") && !urls.is_empty() {
                let next = (idx + 1) % urls.len();
                self.state.lightbox_media = Some((urls, next));
                cx.notify();
            }
            return;
        }

        if let Some(target) = self.state.capturing_shortcut {
            if key.eq_ignore_ascii_case("escape") {
                self.state.capturing_shortcut = None;
                cx.notify();
                return;
            }
            if target == ShortcutAction::OverlayHoldKey {
                let normalized = match key.to_ascii_lowercase().as_str() {
                    "control" | "ctrl" => "ctrl".to_string(),
                    "alt" => "alt".to_string(),
                    "shift" => "shift".to_string(),
                    "platform" | "meta" | "win" | "super" | "printscreen" | "snapshot" => {
                        return;
                    }
                    other => other.to_string(),
                };
                self.state.settings.shortcut_overlay_key = normalized;
                self.state.shortcut_overlay_active = false;
                self.state.capturing_shortcut = None;
                self.state.save_settings();
                cx.notify();
                return;
            }
            if platform
                || function
                || matches!(
                    key.to_ascii_lowercase().as_str(),
                    "control"
                        | "shift"
                        | "alt"
                        | "platform"
                        | "meta"
                        | "win"
                        | "super"
                        | "printscreen"
                        | "snapshot"
                )
            {
                return;
            }
            let mut parts = Vec::new();
            if ctrl {
                parts.push("ctrl");
            }
            if shift {
                parts.push("shift");
            }
            if alt {
                parts.push("alt");
            }
            parts.push(key);
            let binding = parts.join("+").to_ascii_lowercase();
            match target {
                ShortcutAction::CommandPalette => {
                    self.state.settings.shortcuts.command_palette = binding;
                }
                ShortcutAction::ToggleSidebar => {
                    self.state.settings.shortcuts.toggle_sidebar = binding;
                }
                ShortcutAction::Refresh => {
                    self.state.settings.shortcuts.refresh = binding;
                }
                ShortcutAction::FocusSearch => {
                    self.state.settings.shortcuts.focus_search = binding;
                }
                ShortcutAction::NavigateBack => {
                    self.state.settings.shortcuts.navigate_back = binding;
                }
                ShortcutAction::OverlayHoldKey => {}
            }
            self.state.capturing_shortcut = None;
            self.state.save_settings();
            cx.notify();
            return;
        }

        let hold_key = self
            .state
            .settings
            .shortcut_overlay_key
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            hold_key.as_str(),
            "ctrl" | "control" | "alt" | "shift" | "always" | "off"
        ) && !ctrl
            && !shift
            && !alt
            && !platform
            && !function
            && key.eq_ignore_ascii_case(&hold_key)
        {
            if !self.state.shortcut_overlay_active {
                self.state.shortcut_overlay_active = true;
                cx.notify();
            }
            return;
        }

        let shortcuts = &self.state.settings.shortcuts;
        if KeyboardShortcuts::matches_unreserved(
            &shortcuts.command_palette,
            ctrl,
            shift,
            alt,
            platform,
            function,
            key,
        ) {
            self.toggle_command_palette(window, cx);
        } else if KeyboardShortcuts::matches_unreserved(
            &shortcuts.toggle_sidebar,
            ctrl,
            shift,
            alt,
            platform,
            function,
            key,
        ) {
            self.toggle_sidebar(cx);
        } else if KeyboardShortcuts::matches_unreserved(
            &shortcuts.refresh,
            ctrl,
            shift,
            alt,
            platform,
            function,
            key,
        ) || (!ctrl
            && !shift
            && !alt
            && !platform
            && !function
            && key.eq_ignore_ascii_case("f5"))
        {
            self.refresh_installed_inventory(true, cx);
        } else if KeyboardShortcuts::matches_unreserved(
            &shortcuts.focus_search,
            ctrl,
            shift,
            alt,
            platform,
            function,
            key,
        ) {
            self.search_input.focus_handle(cx).focus(window, cx);
        } else if KeyboardShortcuts::matches_unreserved(
            &shortcuts.navigate_back,
            ctrl,
            shift,
            alt,
            platform,
            function,
            key,
        ) && matches!(self.state.screen, Screen::AppDetail(_))
        {
            self.go_back(cx);
        } else if ctrl && !shift && !alt && !platform && !function {
            match key {
                "1" => self.navigate(Screen::Discover, cx),
                "2" => self.navigate(Screen::Browse, cx),
                "3" => self.navigate(Screen::Packs, cx),
                "4" => self.navigate(Screen::Library, cx),
                "5" => self.navigate(Screen::Startup, cx),
                "6" => self.navigate(Screen::Updates, cx),
                "7" => self.navigate(Screen::Queue, cx),
                "8" => self.navigate(Screen::Settings, cx),
                "9" => self.navigate(Screen::Support, cx),
                "0" => self.navigate(Screen::About, cx),
                "l" => self.navigate(Screen::Logs, cx),
                _ => {}
            }
        } else if key.eq_ignore_ascii_case("escape") && self.state.pending_update_plan.is_some() {
            self.state.pending_update_plan = None;
            cx.notify();
        } else if key.eq_ignore_ascii_case("escape") && self.state.running_conflict_prompt.is_some()
        {
            self.resolve_running_app_prompt(false, false, cx);
        } else if key.eq_ignore_ascii_case("escape") && self.state.confirm_delete_startup.is_some()
        {
            self.state.confirm_delete_startup = None;
            cx.notify();
        } else if key.eq_ignore_ascii_case("escape")
            && self.state.confirm_delete_startup_batch.is_some()
        {
            self.state.confirm_delete_startup_batch = None;
            cx.notify();
        } else if key.eq_ignore_ascii_case("escape")
            && self.state.uninstall_confirm_prompt.is_some()
        {
            self.state.uninstall_confirm_prompt = None;
            cx.notify();
        } else if key.eq_ignore_ascii_case("escape") && self.state.onboarding_open {
            self.state.settings.onboarding_completed = true;
            self.state.onboarding_open = false;
            self.state.onboarding_step = 0;
            self.state.save_settings();
            cx.notify();
        } else if key.eq_ignore_ascii_case("escape") && self.state.command_palette_open {
            self.close_command_palette(window, cx);
        } else if key.eq_ignore_ascii_case("escape")
            && matches!(self.state.screen, Screen::AppDetail(_))
        {
            self.go_back(cx);
        } else if key.eq_ignore_ascii_case("escape") && self.state.footprint_drawer_app_id.is_some()
        {
            self.close_footprint_drawer(cx);
        } else if key.eq_ignore_ascii_case("escape")
            && (self.state.cleaner.confirm_modal_open || self.state.cleaner.show_result_modal)
        {
            self.dismiss_cleaner_modals(cx);
        } else if key.eq_ignore_ascii_case("escape") && self.state.shortcut_overlay_active {
            self.state.shortcut_overlay_active = false;
            cx.notify();
        }
    }
}
