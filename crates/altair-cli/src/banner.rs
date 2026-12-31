//! Compact Unicode/ANSI terminal banner for interactive CLI sessions.
//! Strictly suppressed for `--json`, `--no-banner`, and non-TTY stdout so scripts remain clean.

use std::io::IsTerminal as _;

const BANNER_LINES: &[&str] = &[
    r"    ✦    _    _ _        _      ",
    r"   /|\  / \  | | |_ __ _(_)_ __ ",
    r"  /_|_\ / _ \ | | __/ _` | | '__|",
    r"   \|/ / ___ \| | || (_| | | |   ",
    r"    ✦ /_/   \_\_|\__\__,_|_|_|   ",
];

pub fn should_render_banner(is_tty: bool, json: bool, no_banner: bool) -> bool {
    is_tty && !json && !no_banner
}

pub fn should_use_ansi(is_tty: bool, no_color_env: bool) -> bool {
    is_tty && !no_color_env
}

pub fn format_banner(version: &str, use_ansi: bool) -> String {
    let mut out = String::new();
    for (idx, line) in BANNER_LINES.iter().enumerate() {
        if use_ansi {
            let color = match idx {
                0 => "\x1b[38;5;75m",
                1 => "\x1b[38;5;111m",
                2 => "\x1b[38;5;147m",
                3 => "\x1b[38;5;183m",
                _ => "\x1b[38;5;219m",
            };
            out.push_str(color);
            out.push_str(line);
            out.push_str("\x1b[0m");
        } else {
            out.push_str(line);
        }
        if idx == BANNER_LINES.len() - 1 {
            if use_ansi {
                out.push_str(&format!(
                    "  \x1b[1mApp Store CLI\x1b[0m \x1b[2mv{version}\x1b[0m"
                ));
            } else {
                out.push_str(&format!("  App Store CLI v{version}"));
            }
        }
        out.push('\n');
    }
    out
}

pub fn print_banner_if_allowed(json: bool, no_banner: bool) {
    let is_tty = std::io::stdout().is_terminal();
    if !should_render_banner(is_tty, json, no_banner) {
        return;
    }
    let no_color = std::env::var_os("NO_COLOR").is_some();
    let use_ansi = should_use_ansi(is_tty, no_color) && enable_vt_processing();
    print!("{}", format_banner(env!("CARGO_PKG_VERSION"), use_ansi));
}

#[cfg(windows)]
fn enable_vt_processing() -> bool {
    use windows::Win32::System::Console::{
        CONSOLE_MODE, ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle,
        STD_OUTPUT_HANDLE, SetConsoleMode,
    };
    // SAFETY: Standard Win32 console handle query and mode bit enable.
    unsafe {
        let Ok(handle) = GetStdHandle(STD_OUTPUT_HANDLE) else {
            return false;
        };
        let mut mode = CONSOLE_MODE::default();
        if GetConsoleMode(handle, &mut mode).is_err() {
            return false;
        }
        if (mode.0 & ENABLE_VIRTUAL_TERMINAL_PROCESSING.0) != 0 {
            return true;
        }
        SetConsoleMode(
            handle,
            CONSOLE_MODE(mode.0 | ENABLE_VIRTUAL_TERMINAL_PROCESSING.0),
        )
        .is_ok()
    }
}

#[cfg(not(windows))]
fn enable_vt_processing() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::{format_banner, should_render_banner, should_use_ansi};

    #[test]
    fn suppresses_banner_for_json_non_tty_and_flag() {
        assert!(should_render_banner(true, false, false));
        assert!(!should_render_banner(false, false, false));
        assert!(!should_render_banner(true, true, false));
        assert!(!should_render_banner(true, false, true));
    }

    #[test]
    fn ansi_respects_no_color_and_tty() {
        assert!(should_use_ansi(true, false));
        assert!(!should_use_ansi(true, true));
        assert!(!should_use_ansi(false, false));

        let plain = format_banner("0.7.1", false);
        assert!(!plain.contains("\x1b["));
        assert!(plain.contains("App Store CLI v0.7.1"));

        let colored = format_banner("0.7.1", true);
        assert!(colored.contains("\x1b["));
        assert!(colored.contains("0.7.1"));
    }
}
