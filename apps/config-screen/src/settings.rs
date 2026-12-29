use crate::bindings::{self, Binding};
use quickshelf::storage;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const KEYS: [&str; 36] = [
    "font",
    "terminal",
    "editor",
    "wallpaper",
    "browser",
    "file_manager",
    "wallpaper_mode",
    "wallpaper_transition",
    "wallpaper_duration",
    "animations",
    "animation_speed",
    "window_animation",
    "workspace_animation",
    "bind_terminal",
    "bind_browser",
    "bind_files",
    "bind_config",
    "bind_close",
    "animate_windows",
    "animate_borders",
    "animate_workspaces",
    "wallpaper_position",
    "active_opacity",
    "inactive_opacity",
    "keyboard_layout",
    "natural_scroll",
    "battery_display",
    "notification_corner",
    "launcher_window_mode",
    "launcher_progress",
    "launcher_progress_style",
    "launcher_apps_per_page",
    "clipboard_trash_days",
    "stt_corner",
    "stt_visualizer",
    "popup_animation",
];
const DEFAULTS: [&str; KEYS.len()] = [
    "JetBrainsMono Nerd Font",
    "kitty",
    "nano",
    "",
    "",
    "nautilus",
    "auto",
    "grow",
    "1",
    "1",
    "normal",
    "crt-stepped",
    "slidevert",
    "SUPER + T",
    "SUPER + W",
    "SUPER + E",
    "SUPER + ALT + C",
    "SUPER + Q",
    "1",
    "1",
    "1",
    "center",
    "0.95",
    "0.85",
    "us",
    "0",
    "auto",
    "top-right",
    "flexible",
    "1",
    "bar",
    "24",
    "30",
    "top-right",
    "waveform",
    "inherit",
];

pub fn choices(index: usize) -> &'static [&'static str] {
    match KEYS.get(index).copied().unwrap_or_default() {
        "launcher_window_mode" => &["flexible", "solid"],
        "launcher_progress_style" => &["bar", "spinner"],
        "battery_display" => &["auto", "on", "off"],
        "notification_corner" | "stt_corner" => {
            &["top-right", "bottom-right", "bottom-left", "top-left"]
        }
        "stt_visualizer" => &["waveform", "bars"],
        "popup_animation" => &["inherit", "stepped", "smooth", "off"],
        "wallpaper_mode" => &["auto", "fill", "fit", "stretch", "center"],
        "wallpaper_transition" => &["none", "grow", "fade", "wipe"],
        "wallpaper_position" => &[
            "center",
            "top",
            "bottom",
            "left",
            "right",
            "top-left",
            "top-right",
            "bottom-left",
            "bottom-right",
        ],
        "animations" | "animate_windows" | "animate_borders" | "animate_workspaces"
        | "natural_scroll" | "launcher_progress" => &["1", "0"],
        "animation_speed" => &["slow", "normal", "fast"],
        "window_animation" => &["crt-stepped", "crt-smooth", "slide", "popin"],
        "workspace_animation" => &["slidevert", "slide", "fade"],
        _ => &[],
    }
}

fn migrate_value<'a>(key: &str, value: &'a str) -> &'a str {
    match (key, value) {
        ("DEVDOTS_POPUP_ANIMATION", "1") => "stepped",
        ("DEVDOTS_POPUP_ANIMATION", "0") => "off",
        _ => value,
    }
}

pub fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

pub fn validate(index: usize, value: &str) -> io::Result<()> {
    let key = KEYS.get(index).copied().unwrap_or("bind_custom");
    let options = choices(index);
    let valid = !value.chars().any(char::is_control)
        && if !options.is_empty() {
            options.contains(&value)
        } else {
            match key {
                "browser" => {
                    value.is_empty() || (value.ends_with(".desktop") && simple_name(value))
                }
                "terminal" | "editor" | "file_manager" => simple_name(value),
                "keyboard_layout" => {
                    !value.is_empty()
                        && value
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b",_".contains(&b))
                }
                "active_opacity" | "inactive_opacity" => {
                    value.parse::<f32>().is_ok_and(|n| (0.1..=1.0).contains(&n))
                }
                "launcher_apps_per_page" => {
                    value.parse::<u16>().is_ok_and(|n| (1..=24).contains(&n))
                }
                "clipboard_trash_days" => value.parse::<u16>().is_ok_and(|n| n <= 3650),
                "wallpaper_duration" => value
                    .parse::<f32>()
                    .is_ok_and(|n| (0.1..=60.0).contains(&n)),
                key if key.starts_with("bind_") => valid_binding(value),
                _ => true,
            }
        };
    if valid {
        Ok(())
    } else {
        Err(invalid(format!("Invalid value for {key}: {value:?}")))
    }
}

fn simple_name(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

fn valid_binding(value: &str) -> bool {
    let mut parts = value.split('+').map(str::trim).collect::<Vec<_>>();
    let Some(key) = parts.pop() else { return false };
    let mut seen = Vec::new();
    let valid_key = simple_name(key)
        || key.split_once(':').is_some_and(|(kind, code)| {
            matches!(kind, "mouse" | "code")
                && !code.is_empty()
                && code.bytes().all(|byte| byte.is_ascii_digit())
        });
    valid_key
        && parts.into_iter().all(|modifier| {
            let known = ["SUPER", "ALT", "SHIFT", "CTRL"].contains(&modifier);
            let unique = !seen.contains(&modifier);
            seen.push(modifier);
            known && unique
        })
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("devdots")
}

#[derive(Clone)]
pub struct UserConfig {
    values: BTreeMap<String, String>,
    pub bindings: Vec<Binding>,
}

impl UserConfig {
    pub fn load() -> io::Result<Self> {
        Self::load_from(&config_dir())
    }

    fn load_from(directory: &Path) -> io::Result<Self> {
        let bindings = bindings::load(
            directory
                .parent()
                .ok_or_else(|| invalid("Invalid configuration directory"))?,
        )?;
        let mut config = Self {
            values: BTreeMap::new(),
            bindings,
        };
        let keys: Vec<_> = config.keys().into_iter().map(str::to_owned).collect();
        let values = &mut config.values;
        for (index, name) in keys.iter().enumerate() {
            let key = format!("DEVDOTS_{}", name.to_ascii_uppercase());
            if let Ok(value) = std::env::var(&key) {
                let value = migrate_value(&key, &value);
                if validate(index, value).is_ok() {
                    values.insert(key, value.into());
                }
            }
        }
        match fs::read_to_string(directory.join("settings.env")) {
            Ok(text) => values.extend(text.lines().filter_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.starts_with("DEVDOTS_")
                    && !matches!(key, "DEVDOTS_THEME" | "DEVDOTS_STT_MODE"))
                .then(|| (key.into(), migrate_value(key, value).into()))
            })),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let legacy: BTreeMap<String, toml::Value> =
                    storage::load(&directory.join("config-screen.toml"))?;
                for (index, key) in keys.iter().enumerate() {
                    if let Some(value) = legacy
                        .get(key)
                        .and_then(toml::Value::as_str)
                        .filter(|value| validate(index, value).is_ok())
                    {
                        values.insert(
                            format!("DEVDOTS_{}", key.to_ascii_uppercase()),
                            value.to_string(),
                        );
                    }
                }
            }
            Err(error) => return Err(error),
        }
        Ok(config)
    }

    pub fn keys(&self) -> Vec<&str> {
        KEYS.into_iter()
            .chain(
                self.bindings
                    .iter()
                    .map(|binding| binding.key.as_str())
                    .filter(|key| !KEYS.contains(key)),
            )
            .collect()
    }

    pub fn key_index(&self, key: &str) -> io::Result<usize> {
        self.keys()
            .iter()
            .position(|candidate| *candidate == key)
            .ok_or_else(|| invalid(format!("unknown config key '{key}'")))
    }

    pub fn values(&self) -> Vec<&str> {
        self.keys()
            .into_iter()
            .enumerate()
            .map(|(index, key)| {
                self.values
                    .get(&format!("DEVDOTS_{}", key.to_ascii_uppercase()))
                    .map(String::as_str)
                    .or_else(|| {
                        self.bindings
                            .iter()
                            .find(|binding| binding.key == key)
                            .map(|binding| binding.chord.as_str())
                    })
                    .unwrap_or_else(|| DEFAULTS[index])
            })
            .collect()
    }

    pub fn set(&mut self, index: usize, value: String) {
        let key = self.keys()[index].to_ascii_uppercase();
        self.values.insert(format!("DEVDOTS_{key}"), value);
    }

    fn validate_bindings(&self) -> io::Result<()> {
        let mut seen = BTreeSet::new();
        for binding in &self.bindings {
            let env = format!("DEVDOTS_{}", binding.key.to_ascii_uppercase());
            let value = self
                .values
                .get(&env)
                .map_or(binding.chord.as_str(), String::as_str);
            let mut parts: Vec<_> = value
                .split('+')
                .map(|part| part.trim().to_ascii_lowercase())
                .collect();
            parts.sort_unstable();
            if !seen.insert((binding.resize_scope, parts)) {
                return Err(invalid(format!("Shortcut is assigned twice: {value}")));
            }
        }
        Ok(())
    }

    fn write(&self, path: &Path, preview: bool) -> io::Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Missing settings directory"))?;
        fs::create_dir_all(parent)?;
        let temporary = path.with_added_extension(format!("{}.new", std::process::id()));
        let result = (|| {
            let mut file = File::create(&temporary)?;
            if preview {
                writeln!(file, "DEVDOTS_PREVIEW_PID={}", std::process::id())?;
            }
            for (key, value) in &self.values {
                writeln!(file, "{key}={value}")?;
            }
            file.sync_all()?;
            fs::rename(&temporary, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

fn lock_file(path: PathBuf) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
}

pub fn save_changes(changes: impl IntoIterator<Item = (String, String)>) -> io::Result<UserConfig> {
    let directory = config_dir();
    fs::create_dir_all(&directory)?;
    let lock = lock_file(directory.join("settings.lock"))?;
    lock.lock()?;
    let mut config = UserConfig::load_from(&directory)?;
    for (key, value) in changes {
        let index = config.key_index(&key)?;
        validate(index, &value)?;
        config.set(index, value);
    }
    config.validate_bindings()?;
    config.write(&directory.join("settings.env"), false)?;
    Ok(config)
}

pub fn desktop_command(program: &str, args: &[&str]) -> io::Result<()> {
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{program} exited with {status}")))
    }
}

fn in_hyprland() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
}

pub fn set_system_browser(browser: &str) -> io::Result<()> {
    if browser.is_empty() {
        return Ok(());
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some() {
        desktop_command("xdg-settings", &["set", "default-web-browser", browser])?;
    }
    Ok(())
}

pub fn set_system_file_manager(value: &str) -> io::Result<()> {
    if (std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some())
        && value.ends_with(".desktop")
    {
        desktop_command("xdg-mime", &["default", value, "inode/directory"])?;
    }
    Ok(())
}

pub fn apply_wallpaper(config: &UserConfig) -> io::Result<()> {
    if !in_hyprland() {
        return Ok(());
    }
    let values = config.values();
    let fallback = dirs::cache_dir().map(|path| path.join("current_wallpaper.png"));
    let path = if values[3].is_empty() {
        fallback
            .as_deref()
            .and_then(Path::to_str)
            .filter(|path| Path::new(path).is_file())
    } else {
        Some(values[3])
    };
    let Some(path) = path else { return Ok(()) };
    if !Path::new(path).is_file() {
        return Err(invalid("Wallpaper file does not exist"));
    }
    let helper = dirs::config_dir()
        .ok_or_else(|| invalid("Missing user configuration directory"))?
        .join("matugen/apply-wallpaper.py");
    let helper = helper
        .to_str()
        .ok_or_else(|| invalid("Invalid wallpaper helper path"))?;
    desktop_command(
        "python3",
        &[helper, path, values[6], values[7], values[8], values[21]],
    )
}

#[derive(Default)]
pub struct Preview {
    environment: Option<(PathBuf, File)>,
    wallpaper: bool,
}

impl Preview {
    pub fn apply(
        &mut self,
        baseline: &UserConfig,
        draft: &UserConfig,
        index: usize,
    ) -> io::Result<()> {
        if !in_hyprland() {
            return Ok(());
        }
        if matches!(index, 3 | 6..=8 | 21) {
            let path = baseline.values()[3];
            let restorable = if path.is_empty() {
                dirs::cache_dir().is_some_and(|p| p.join("current_wallpaper.png").is_file())
            } else {
                Path::new(path).is_file()
            };
            if !restorable {
                return Err(invalid(
                    "Save to apply wallpaper. No previous wallpaper is available for Undo.",
                ));
            }
            apply_wallpaper(draft)?;
            self.wallpaper = true;
        } else if matches!(index, 1 | 4 | 5 | 9..=20 | 22..=27 | 32..) {
            draft.validate_bindings()?;
            if self.environment.is_none() {
                let runtime = std::env::var_os("XDG_RUNTIME_DIR")
                    .ok_or_else(|| invalid("Missing XDG_RUNTIME_DIR"))?;
                let directory = PathBuf::from(runtime).join("devdots");
                fs::create_dir_all(&directory)?;
                let lock = lock_file(directory.join("settings-preview.lock"))?;
                lock.try_lock()
                    .map_err(|_| invalid("Another configuration screen is previewing settings"))?;
                self.environment = Some((directory.join("settings-preview.env"), lock));
            }
            let (path, _) = self.environment.as_ref().unwrap();
            draft.write(path, true)?;
            desktop_command("hyprctl", &["reload"])?;
        }
        Ok(())
    }

    pub fn finish(&mut self, restore: Option<&UserConfig>) -> io::Result<()> {
        let environment = if let Some((path, _lock)) = self.environment.take() {
            let removal = fs::remove_file(path);
            let reload = desktop_command("hyprctl", &["reload"]);
            removal.and(reload)
        } else {
            Ok(())
        };
        let wallpaper = if std::mem::take(&mut self.wallpaper) {
            restore.map_or(Ok(()), apply_wallpaper)
        } else {
            Ok(())
        };
        environment.and(wallpaper)
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let saved = UserConfig::load().ok();
        let _ = self.finish(saved.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_duplicate_keybinds_independent_of_modifier_order() {
        let mut config = UserConfig {
            values: BTreeMap::new(),
            bindings: bindings::load(Path::new("nonexistent-config")).unwrap(),
        };
        config.set(13, "ALT + SUPER + C".into());
        assert!(config.validate_bindings().is_err());
        config.set(13, "ALT + SUPER + F12".into());
        assert!(config.validate_bindings().is_ok());
    }

    #[test]
    fn rejects_invalid_numbers_controls_and_shell_syntax() {
        for (index, value) in [
            (1, "kitty; other"),
            (4, "firefox"),
            (8, "NaN"),
            (13, "SUPER + SUPER + T"),
            (22, "1.5"),
            (3, "image.png\nDEVDOTS_ANIMATIONS=0"),
        ] {
            assert!(validate(index, value).is_err(), "{value:?}");
        }
        assert!(validate(4, "org.mozilla.firefox.desktop").is_ok());
        assert!(validate(13, "SUPER + SHIFT + F12").is_ok());
        assert!(validate(3, "/tmp/a wallpaper=1.png").is_ok());
    }
}
