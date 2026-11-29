use crate::app::settings_path;
use std::fs;
use std::path::PathBuf;

/// Colors extracted from the current matugen wallpaper palette.
///
/// When a wallpaper changes, matugen writes `~/.config/matugen/env` with
/// shell-style color variables. This module reads them so the config TUI
/// follows dynamic theming: the UI recolors itself to match the wallpaper.
#[derive(Debug, Clone, Default)]
pub struct Theme {
    pub background: String,
    pub foreground: String,
    pub color1: String, // primary accent
    pub color2: String,
    pub color4: String, // blue accent
    pub color5: String, // magenta accent
    pub color6: String, // cyan accent
}

impl Theme {
    /// Build a theme from the matugen env file if present, otherwise fall back
    /// to a sensible dark default.
    pub fn current() -> Self {
        let env_path = PathBuf::from(
            std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| "~/.config".to_string()),
        )
        .join("matugen")
        .join("env");

        match fs::read_to_string(&env_path) {
            Ok(text) => Self::from_env(&text),
            Err(_) => Self::dark_default(),
        }
    }

    fn from_env(text: &str) -> Self {
        let mut theme = Self::dark_default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // Expect `NAME="#rrggbb"` or `NAME=#rrggbb`
            if let Some((key, val)) = line.split_once('=') {
                let key = key.trim();
                let val = val.trim().trim_matches('"');
                match key {
                    "background" => theme.background = val.into(),
                    "foreground" => theme.foreground = val.into(),
                    "color1" => theme.color1 = val.into(),
                    "color2" => theme.color2 = val.into(),
                    "color4" => theme.color4 = val.into(),
                    "color5" => theme.color5 = val.into(),
                    "color6" => theme.color6 = val.into(),
                    _ => {}
                }
            }
        }
        theme
    }

    fn dark_default() -> Self {
        Self {
            background: "#1a1218".into(),
            foreground: "#f2dde4".into(),
            color1: "#f4a0b8".into(),
            color2: "#a0d8ef".into(),
            color4: "#7dc4e4".into(),
            color5: "#c4a7e7".into(),
            color6: "#89b4fa".into(),
        }
    }

    /// Resolve the repo-relative `config/settings.toml` path for documentation.
    pub fn settings_path() -> PathBuf {
        settings_path()
    }
}
