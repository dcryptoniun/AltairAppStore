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
