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

/// Complete `.toml` theme definition for Altair's theme engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltairThemeDef {
    pub name: String,
    #[serde(default)]
    pub mode: ThemePolarity,
    #[serde(default)]
    pub backdrop: BackdropMode,
    pub colors: AltairThemeColors,
}

impl AltairThemeDef {
    /// Parses a `.toml` theme definition from string contents.
    pub fn from_toml(raw: &str) -> Result<Self> {
        Ok(toml::from_str(raw)?)
    }

    /// Loads all `.toml` themes from a directory, sorted by name.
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
