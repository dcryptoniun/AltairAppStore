use altair_core::{
    AltairSettings, AltairThemeDef, BackdropMode, CUSTOM_LOCAL_THEME_NAME, ThemePolarity,
    contrast_foreground_hex, is_custom_local_theme, normalize_hex_color, parse_hex_u32_rgba,
};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Window, WindowBackgroundAppearance, px, rgb, rgba};
use std::path::Path;

const BUILTIN_THEMES: &[&str] = &[
    include_str!("../../../assets/themes/altair-midnight.toml"),
    include_str!("../../../assets/themes/fluent-mica-dark.toml"),
    include_str!("../../../assets/themes/fluent-mica-light.toml"),
    include_str!("../../../assets/themes/glass.toml"),
    include_str!("../../../assets/themes/glass-light.toml"),
    include_str!("../../../assets/themes/catppuccin-mocha.toml"),
    include_str!("../../../assets/themes/tokyo-night.toml"),
    include_str!("../../../assets/themes/nord.toml"),
    include_str!("../../../assets/themes/milk.toml"),
    include_str!("../../../assets/themes/chai.toml"),
    include_str!("../../../assets/themes/coffee.toml"),
    include_str!("../../../assets/themes/crt.toml"),
    include_str!("../../../assets/themes/cyberpunk.toml"),
    include_str!("../../../assets/themes/hacker.toml"),
];

/// Loads all built-in `.toml` themes plus any user-supplied `.toml` presets from `custom_dir`.
pub fn load_all_themes(custom_dir: &Path) -> Vec<AltairThemeDef> {
    let mut themes: Vec<AltairThemeDef> = BUILTIN_THEMES
        .iter()
        .filter_map(|raw| AltairThemeDef::from_toml(raw).ok())
        .collect();

    for custom in AltairThemeDef::load_dir(custom_dir) {
        if let Some(existing) = themes
            .iter_mut()
            .find(|t| t.name.eq_ignore_ascii_case(&custom.name))
        {
            *existing = custom;
        } else {
            themes.push(custom);
        }
    }
    themes
}

/// Loads the optional device-local `Custom` working theme from `path`.
pub fn load_local_custom_theme(path: &Path) -> Option<AltairThemeDef> {
    let raw = std::fs::read_to_string(path).ok()?;
    let mut def = AltairThemeDef::from_toml(&raw).ok()?;
    def.name = CUSTOM_LOCAL_THEME_NAME.to_string();
    Some(def)
}

/// Loads built-in + file-loaded preset themes plus the optional device-local `Custom` theme.
pub fn load_all_themes_with_local(
    custom_dir: &Path,
    local_custom_path: &Path,
) -> Vec<AltairThemeDef> {
    let mut themes = load_all_themes(custom_dir);
    if let Some(local) = load_local_custom_theme(local_custom_path) {
        themes.push(local);
    }
    themes
}

/// Resolves a theme by name, falling back to the first available theme.
pub fn find_theme<'a>(themes: &'a [AltairThemeDef], name: &str) -> &'a AltairThemeDef {
    themes
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(name))
        .unwrap_or_else(|| themes.first().expect("At least one theme must be loaded"))
}

/// Applies an `AltairThemeDef`, backdrop, custom/DWM accent, UI scale, and notification placement
/// to GPUI Component's global `Theme`.
///
/// Built-in and file-loaded preset themes are locked to their defined `backdrop` and `primary`
/// accent; only the device-local `Custom` theme applies user overrides.
pub fn apply_theme(
    def: &AltairThemeDef,
    settings: &AltairSettings,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    let mode = match def.mode {
        ThemePolarity::Dark => ThemeMode::Dark,
        ThemePolarity::Light => ThemeMode::Light,
    };
    Theme::change(mode, None, cx);

    let is_custom = is_custom_local_theme(&def.name);
    let bg = hex_to_hsla(&def.colors.background, 0x0E0E_11FF);
    let surface = hex_to_hsla(&def.colors.surface, 0x1414_19FF);
    let elevated = hex_to_hsla(&def.colors.surface_elevated, 0x1E1E_26FF);
    let border = hex_to_hsla(&def.colors.border, 0xFFFF_FF18);
    let fg = hex_to_hsla(&def.colors.foreground, 0xF8FA_FCFF);
    let muted_fg = hex_to_hsla(&def.colors.muted_foreground, 0x94A3_B8FF);
    let base_primary = hex_to_hsla(&def.colors.primary, 0x6366_F1FF);
    let base_primary_fg = hex_to_hsla(&def.colors.primary_foreground, 0xFFFF_FFFF);

    let (primary, primary_fg) = if is_custom {
        let custom_hex = settings
            .custom_accent_hex
            .as_deref()
            .and_then(normalize_hex_color);
        if let Some(hex) = custom_hex {
            let fg_hex = contrast_foreground_hex(&hex);
            (
                hex_to_hsla(&hex, 0x6366_F1FF),
                hex_to_hsla(fg_hex, 0xFFFF_FFFF),
            )
        } else if settings.sync_windows_accent
            && let Some((dwm_hsla, dwm_fg)) = read_windows_dwm_accent_with_fg()
        {
            (dwm_hsla, dwm_fg)
        } else {
            (base_primary, base_primary_fg)
        }
    } else {
        (base_primary, base_primary_fg)
    };
    let accent = hex_to_hsla(&def.colors.accent, 0x22D3_EEFF);
    let accent_fg = hex_to_hsla(&def.colors.accent_foreground, 0x041E_2BFF);
    let success = hex_to_hsla(&def.colors.success, 0x22C5_5EFF);
    let warning = hex_to_hsla(&def.colors.warning, 0xF59E_0BFF);
    let danger = hex_to_hsla(&def.colors.danger, 0xEF44_44FF);

    let backdrop = if is_custom {
        settings.backdrop
    } else {
        def.backdrop
    };
    // Layered frosted transparency inspired by RustyFiles HyperGlass: Acrylic lets the
    // blurred desktop wallpaper breathe visibly through dark/light panes while keeping
    // menus/popovers legible. Mica uses a gentler tint; Solid stays fully opaque.
    let is_light = mode == ThemeMode::Light;
    let (window_bg, sidebar_bg, title_bar_bg, popover_bg, secondary_bg, muted_bg) = match backdrop {
        BackdropMode::Acrylic if is_light => (
            bg.opacity(0.50),
            surface.opacity(0.38),
            surface.opacity(0.44),
            surface.opacity(0.86),
            elevated.opacity(0.52),
            surface.opacity(0.42),
        ),
        BackdropMode::Acrylic => (
            bg.opacity(0.36),
            surface.opacity(0.26),
            surface.opacity(0.32),
            surface.opacity(0.80),
            elevated.opacity(0.40),
            surface.opacity(0.32),
        ),
        BackdropMode::Mica if is_light => (
            bg.opacity(0.76),
            surface.opacity(0.68),
            surface.opacity(0.74),
            surface.opacity(0.94),
            elevated,
            surface.opacity(0.82),
        ),
        BackdropMode::Mica => (
            bg.opacity(0.70),
            surface.opacity(0.60),
            surface.opacity(0.66),
            surface.opacity(0.92),
            elevated,
            surface.opacity(0.78),
        ),
        BackdropMode::Solid => (
            bg,
            surface.opacity(0.92),
            surface.opacity(0.94),
            surface,
            elevated,
            surface,
        ),
    };

    let scale = settings.sanitized_font_scale();
    let placement = crate::toasts::to_gpui_anchor(settings.notification_placement);

    Theme::update(cx, |theme| {
        theme.mode = mode;
        theme.font_size = px(16.0 * scale);
        theme.mono_font_size = px(13.0 * scale);
        theme.notification.placement = placement;
        theme.colors.background = window_bg;
        theme.colors.foreground = fg;
        theme.colors.popover = popover_bg;
        theme.colors.popover_foreground = fg;
        theme.colors.secondary = secondary_bg;
        theme.colors.secondary_hover = elevated.opacity(if backdrop == BackdropMode::Acrylic {
            0.62
        } else {
            0.85
        });
        theme.colors.secondary_foreground = fg;
        theme.colors.muted = muted_bg;
        theme.colors.muted_foreground = muted_fg;
        theme.colors.border = border;
        theme.colors.input = border;
        theme.colors.primary = primary;
        theme.colors.primary_hover = primary.opacity(0.88);
        theme.colors.primary_active = primary.opacity(0.78);
        theme.colors.primary_foreground = primary_fg;
        theme.colors.accent = accent;
        theme.colors.accent_foreground = accent_fg;
        theme.colors.sidebar = sidebar_bg;
        theme.colors.sidebar_foreground = fg;
        theme.colors.sidebar_border = border;
        theme.colors.sidebar_primary = primary;
        theme.colors.sidebar_primary_foreground = primary_fg;
        theme.colors.sidebar_accent = secondary_bg;
        theme.colors.sidebar_accent_foreground = fg;
        theme.colors.title_bar = title_bar_bg;
        theme.colors.title_bar_border = border;
        theme.colors.success = success;
        theme.colors.warning = warning;
        theme.colors.danger = danger;
        theme.colors.danger_foreground = rgb(0xFF_FF_FF).into();
        theme.colors.ring = primary;
    });

    if let Some(win) = window {
        let appearance = match backdrop {
            BackdropMode::Mica | BackdropMode::Acrylic => WindowBackgroundAppearance::Blurred,
            BackdropMode::Solid => WindowBackgroundAppearance::Opaque,
        };
        win.set_background_appearance(appearance);
    }
}

fn hex_to_hsla(hex: &str, fallback: u32) -> Hsla {
    let val = parse_hex_u32_rgba(hex).unwrap_or(fallback);
    rgba(val).into()
}

/// Converts a Windows `HKCU\Software\Microsoft\Windows\DWM\AccentColor` ABGR `u32` into opaque RGBA `u32`.
pub fn dwm_abgr_to_rgba_u32(abgr: u32) -> u32 {
    let r = abgr & 0xFF;
    let g = (abgr >> 8) & 0xFF;
    let b = (abgr >> 16) & 0xFF;
    (r << 24) | (g << 16) | (b << 8) | 0xFF
}

/// Reads Windows DWM `AccentColor` as a `(#RRGGBB, contrast_fg_#RRGGBB)` hex pair.
#[cfg(windows)]
pub fn read_windows_dwm_accent_hex_pair() -> Option<(String, String)> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let dwm = hkcu
        .open_subkey_with_flags(r"Software\Microsoft\Windows\DWM", KEY_READ)
        .ok()?;
    let abgr: u32 = dwm
        .get_value("AccentColor")
        .or_else(|_| dwm.get_value("ColorizationColor"))
        .ok()?;
    let rgba_u32 = dwm_abgr_to_rgba_u32(abgr);
    let r = ((rgba_u32 >> 24) & 0xFF) as u8;
    let g = ((rgba_u32 >> 16) & 0xFF) as u8;
    let b = ((rgba_u32 >> 8) & 0xFF) as u8;
    let hex = format!("#{r:02X}{g:02X}{b:02X}");
    let fg_hex = contrast_foreground_hex(&hex).to_string();
    Some((hex, fg_hex))
}

#[cfg(not(windows))]
pub fn read_windows_dwm_accent_hex_pair() -> Option<(String, String)> {
    None
}

/// Reads Windows DWM `AccentColor` alongside a readable foreground contrast color.
pub fn read_windows_dwm_accent_with_fg() -> Option<(Hsla, Hsla)> {
    let (hex, fg_hex) = read_windows_dwm_accent_hex_pair()?;
    Some((
        hex_to_hsla(&hex, 0x6366_F1FF),
        hex_to_hsla(&fg_hex, 0xFFFF_FFFF),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dwm_abgr_color_converts_to_rgba() {
        // ABGR 0xFF_E0_70_20 => R=0x20, G=0x70, B=0xE0, A=0xFF => 0x2070E0FF
        assert_eq!(dwm_abgr_to_rgba_u32(0xFF_E0_70_20), 0x2070_E0FF);
    }

    #[test]
    fn builtin_themes_parse_with_valid_hex_colors() {
        let themes = load_all_themes(Path::new("__nonexistent__"));
        assert_eq!(themes.len(), 14);
        for theme in &themes {
            let c = &theme.colors;
            for hex in [
                &c.background,
                &c.surface,
                &c.surface_elevated,
                &c.border,
                &c.foreground,
                &c.muted_foreground,
                &c.primary,
                &c.primary_foreground,
                &c.accent,
                &c.accent_foreground,
                &c.success,
                &c.warning,
                &c.danger,
            ] {
                assert!(
                    parse_hex_u32_rgba(hex).is_ok(),
                    "Theme '{}' has invalid color '{}'",
                    theme.name,
                    hex
                );
            }
        }
    }

    #[test]
    fn local_custom_theme_fork_and_load_roundtrip() {
        let base_dir =
            std::env::temp_dir().join(format!("altair_theme_loader_test_{}", std::process::id()));
        let themes_dir = base_dir.join("themes");
        let local_path = base_dir.join("local-custom-theme.toml");
        let _ = std::fs::remove_dir_all(&base_dir);
        std::fs::create_dir_all(&themes_dir).unwrap();

        let presets = load_all_themes(&themes_dir);
        let glass = find_theme(&presets, "Glass");
        let forked = glass.fork_to_local_custom();
        assert!(is_custom_local_theme(&forked.name));
        assert_eq!(forked.base_theme.as_deref(), Some("Glass"));
        forked.save_atomic(&local_path).unwrap();

        // A preset file in themes_dir named "Custom" must be ignored.
        let reserved_path = themes_dir.join("custom.toml");
        forked.save_atomic(&reserved_path).unwrap();
        assert_eq!(load_all_themes(&themes_dir).len(), 14);

        let with_local = load_all_themes_with_local(&themes_dir, &local_path);
        assert_eq!(with_local.len(), 15);
        assert_eq!(
            find_theme(&with_local, CUSTOM_LOCAL_THEME_NAME)
                .base_theme
                .as_deref(),
            Some("Glass")
        );

        let exported = forked.with_exported_overrides(
            "My Glass",
            BackdropMode::Solid,
            Some(("#10B981", "#090D16")),
        );
        assert_eq!(exported.name, "My Glass");
        assert_eq!(exported.backdrop, BackdropMode::Solid);
        assert!(exported.base_theme.is_none());
        assert_eq!(exported.colors.primary, "#10B981");

        let _ = std::fs::remove_dir_all(&base_dir);
    }
}
