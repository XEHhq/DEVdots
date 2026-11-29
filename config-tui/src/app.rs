use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// All user-editable DEVdots settings.
///
/// These are serialized to / deserialized from the runtime settings file
/// (`$XDG_CONFIG_HOME/devdots/settings.toml`). The repo ships
/// `config/settings.toml` as the documented default schema/example.
///
/// Every value here is meant to be tweakable from the config TUI and to flow
/// into the dynamic theming pipeline (matugen -> generated configs).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub wallpaper: WallpaperSettings,
    pub animations: AnimationSettings,
    pub ui: UISettings,
    pub cache_daemon: CacheDaemonSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WallpaperSettings {
    /// fill | fit | stretch | center | tile
    pub fill_mode: String,
    /// awwd / mpvpaper transition type
    pub transition_type: String,
    /// transition duration in seconds
    pub transition_duration: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimationSettings {
    pub enabled: bool,
    /// slow | normal | fast
    pub speed: String,
    pub window_animations: bool,
    pub border_animation: bool,
    pub workspace_animation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UISettings {
    pub font_size: u32,
    /// 0.0 - 1.0
    pub opacity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CacheDaemonSettings {
    pub enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            wallpaper: WallpaperSettings {
                fill_mode: "fill".into(),
                transition_type: "grow".into(),
                transition_duration: 1,
            },
            animations: AnimationSettings {
                enabled: true,
                speed: "normal".into(),
                window_animations: true,
                border_animation: true,
                workspace_animation: true,
            },
            ui: UISettings {
                font_size: 10,
                opacity: 0.90,
            },
            cache_daemon: CacheDaemonSettings { enabled: true },
        }
    }
}

/// Runtime settings path: `$XDG_CONFIG_HOME/devdots/settings.toml`.
///
/// This works whether the binary is run from source or installed to
/// `~/.local/bin/`, and keeps user settings separate from the repo.
pub fn settings_path() -> PathBuf {
    // Allow override for testing / custom deployments.
    if let Ok(p) = std::env::var("DEVDOTTS_SETTINGS_PATH") {
        return PathBuf::from(p);
    }
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            std::env::var("HOME")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join(".config")
        });
    config_home.join("devdots").join("settings.toml")
}

/// Load settings from disk, falling back to defaults if missing or invalid.
pub fn load_settings() -> Settings {
    let path = settings_path();
    match fs::read_to_string(&path) {
        Ok(text) => match toml::from_str(&text) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("warn: failed to parse {}: {}", path.display(), e);
                Settings::default()
            }
        },
        Err(_) => Settings::default(),
    }
}

/// Persist settings to disk. Creates parent directories as needed.
pub fn save_settings(settings: &Settings) -> std::io::Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(settings).expect("settings serialize");
    fs::write(path, text)
}

/// Path to the repo-shipped default settings schema (for documentation and
/// for installers that want to seed the user's config).
pub fn repo_default_settings_path() -> PathBuf {
    // Resolve the repo root from this binary's location:
    //   config-tui/target/debug/devdots-config-tui
    // -> parent debug, parent target, parent config-tui, parent = repo root.
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let mut p = exe;
    for _ in 0..4 {
        p = match p.parent() {
            Some(parent) => parent.to_path_buf(),
            None => break,
        };
    }
    p.join("config").join("settings.toml")
}
