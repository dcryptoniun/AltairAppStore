use crate::error::{AltairError, Result};
use crate::settings::BackdropMode;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Theme light/dark polarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePolarity {
    #[default]
    Dark,
    Light,
}

/// Color tokens loaded from an Altair `.toml` theme definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltairThemeColors {
    pub background: String,
    pub surface: String,
    pub surface_elevated: String,
    pub border: String,
    pub foreground: String,
    pub muted_foreground: String,
    pub primary: String,
    pub primary_foreground: String,
    pub accent: String,
    pub accent_foreground: String,
    pub success: String,
    pub warning: String,
    pub danger: String,
}

/// Reserved name for the device-local working theme created when a user edits a locked preset.
pub const CUSTOM_LOCAL_THEME_NAME: &str = "Custom";

/// Returns `true` when `name` refers to the reserved device-local `Custom` theme.
pub fn is_custom_local_theme(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(CUSTOM_LOCAL_THEME_NAME)
}

/// Complete `.toml` theme definition for Altair's theme engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltairThemeDef {
    pub name: String,
    #[serde(default)]
    pub mode: ThemePolarity,
    #[serde(default)]
    pub backdrop: BackdropMode,
    /// Optional source preset name retained on the device-local `Custom` theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_theme: Option<String>,
    pub colors: AltairThemeColors,
}

impl AltairThemeDef {
    /// Parses a `.toml` theme definition from string contents.
    pub fn from_toml(raw: &str) -> Result<Self> {
        Ok(toml::from_str(raw)?)
    }

    /// Serializes this theme definition as formatted TOML.
    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Writes this theme atomically to `path` via a sibling temporary file.
    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let raw = self.to_toml()?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, raw.as_bytes())?;
        if let Err(err) = crate::audit::atomic_replace_file(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }

    /// Forks this preset into a device-local `Custom` theme retaining `base_theme`.
    pub fn fork_to_local_custom(&self) -> Self {
        let mut forked = self.clone();
        forked.base_theme = if is_custom_local_theme(&self.name) {
            self.base_theme.clone()
        } else {
            Some(self.name.clone())
        };
        forked.name = CUSTOM_LOCAL_THEME_NAME.to_string();
        forked
    }

    /// Produces a standalone exportable theme with effective backdrop and primary accent baked in.
    pub fn with_exported_overrides(
        &self,
        export_name: impl Into<String>,
        backdrop: BackdropMode,
        primary_override: Option<(&str, &str)>,
    ) -> Self {
        let mut out = self.clone();
        out.name = export_name.into();
        out.backdrop = backdrop;
        out.base_theme = None;
        if let Some((primary, primary_fg)) = primary_override {
            out.colors.primary = primary.to_string();
            out.colors.primary_foreground = primary_fg.to_string();
        }
        out
    }

    /// Loads all `.toml` themes from a directory, sorted by name, skipping reserved `Custom`.
    pub fn load_dir(dir: &Path) -> Vec<Self> {
        let mut themes = Vec::new();
        let Ok(entries) = fs::read_dir(dir) else {
            return themes;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("toml")
                && let Ok(content) = fs::read_to_string(&path)
                && let Ok(theme) = Self::from_toml(&content)
                && !is_custom_local_theme(&theme.name)
            {
                themes.push(theme);
            }
        }
        themes.sort_by(|a, b| a.name.cmp(&b.name));
        themes
    }
}

/// Parses `#RRGGBB` or `#RRGGBBAA` hex color strings into `(r, g, b, a)` components.
pub fn parse_hex_rgba(hex: &str) -> Result<(u8, u8, u8, u8)> {
    let stripped = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if !stripped.is_ascii() {
        return Err(AltairError::InvalidColor(hex.to_string()));
    }
    match stripped.len() {
        6 => {
            let r = u8::from_str_radix(&stripped[0..2], 16)
                .map_err(|_| AltairError::InvalidColor(hex.to_string()))?;
            let g = u8::from_str_radix(&stripped[2..4], 16)
                .map_err(|_| AltairError::InvalidColor(hex.to_string()))?;
            let b = u8::from_str_radix(&stripped[4..6], 16)
                .map_err(|_| AltairError::InvalidColor(hex.to_string()))?;
            Ok((r, g, b, 255))
        }
        8 => {
            let r = u8::from_str_radix(&stripped[0..2], 16)
                .map_err(|_| AltairError::InvalidColor(hex.to_string()))?;
            let g = u8::from_str_radix(&stripped[2..4], 16)
                .map_err(|_| AltairError::InvalidColor(hex.to_string()))?;
            let b = u8::from_str_radix(&stripped[4..6], 16)
                .map_err(|_| AltairError::InvalidColor(hex.to_string()))?;
            let a = u8::from_str_radix(&stripped[6..8], 16)
                .map_err(|_| AltairError::InvalidColor(hex.to_string()))?;
            Ok((r, g, b, a))
        }
        _ => Err(AltairError::InvalidColor(hex.to_string())),
    }
}

/// Converts `#RRGGBB` or `#RRGGBBAA` into packed `0xRRGGBBAA` integer for GPUI `rgba()`.
pub fn parse_hex_u32_rgba(hex: &str) -> Result<u32> {
    let (r, g, b, a) = parse_hex_rgba(hex)?;
    Ok(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32))
}

/// Normalizes a `#RRGGBB`, `RRGGBB`, or `#RGB` string into uppercase `#RRGGBB`.
pub fn normalize_hex_color(raw: &str) -> Option<String> {
    let stripped = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if stripped.len() == 3 && stripped.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut out = String::from("#");
        for ch in stripped.chars() {
            let up = ch.to_ascii_uppercase();
            out.push(up);
            out.push(up);
        }
        return Some(out);
    }
    if stripped.len() == 6 && stripped.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("#{}", stripped.to_ascii_uppercase()));
    }
    None
}

/// Chooses a readable dark or white foreground color for a given accent hex background.
pub fn contrast_foreground_hex(hex: &str) -> &'static str {
    let Ok((r, g, b, _)) = parse_hex_rgba(hex) else {
        return "#FFFFFF";
    };
    let luminance = (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)) / 255.0;
    if luminance > 0.62 {
        "#090D16"
    } else {
        "#FFFFFF"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_theme() -> AltairThemeDef {
        AltairThemeDef {
            name: "Sample Preset".into(),
            mode: ThemePolarity::Dark,
            backdrop: BackdropMode::Acrylic,
            base_theme: None,
            colors: AltairThemeColors {
                background: "#101010".into(),
                surface: "#181818".into(),
                surface_elevated: "#222222".into(),
                border: "#FFFFFF22".into(),
                foreground: "#F5F5F5".into(),
                muted_foreground: "#A0A0A0".into(),
                primary: "#60A5FA".into(),
                primary_foreground: "#07172C".into(),
                accent: "#67E8F9".into(),
                accent_foreground: "#04252E".into(),
                success: "#22C55E".into(),
                warning: "#F59E0B".into(),
                danger: "#EF4444".into(),
            },
        }
    }

    #[test]
    fn fork_export_and_toml_roundtrip_preserve_metadata() {
        let base = sample_theme();
        let forked = base.fork_to_local_custom();
        assert!(is_custom_local_theme(&forked.name));
        assert_eq!(forked.base_theme.as_deref(), Some("Sample Preset"));

        let parsed = AltairThemeDef::from_toml(&forked.to_toml().unwrap()).unwrap();
        assert_eq!(parsed, forked);

        let exported = forked.with_exported_overrides(
            "My Preset",
            BackdropMode::Solid,
            Some(("#F43F5E", "#FFFFFF")),
        );
        assert_eq!(exported.name, "My Preset");
        assert_eq!(exported.backdrop, BackdropMode::Solid);
        assert!(exported.base_theme.is_none());
        assert_eq!(exported.colors.primary, "#F43F5E");
        assert_eq!(exported.colors.primary_foreground, "#FFFFFF");

        let re_forked = forked.fork_to_local_custom();
        assert_eq!(re_forked.base_theme.as_deref(), Some("Sample Preset"));
    }
}
