use quick_shelf::config::{
    colors_file, config_dir, config_file, data_dir, images_dir, images_file, ipc_socket_path,
    shortcuts_file, style_file, themes_dir, ShelfConfig,
};
use quick_shelf::images::ImageManager;
use quick_shelf::shortcuts::ShortcutManager;
use quick_shelf::themes::list_available_themes;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// DEVdots settings file path: `$XDG_CONFIG_HOME/devdots/settings.toml`.
pub fn devdots_settings_path() -> PathBuf {
    if let Ok(p) = std::env::var("DEVDOTS_SETTINGS_PATH") {
        return PathBuf::from(p);
    }
    let config_home = glib::user_config_dir();
    config_home.join("devdots").join("settings.toml")
}

/// DEVdots settings structure.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DevdotsSettings {
    pub wallpaper: WallpaperSettings,
    pub animations: AnimationSettings,
    pub ui: UISettings,
    pub cache_daemon: CacheDaemonSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WallpaperSettings {
    pub fill_mode: String,
    pub transition_type: String,
    pub transition_duration: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimationSettings {
    pub enabled: bool,
    pub speed: String,
    pub window_animations: bool,
    pub border_animation: bool,
    pub workspace_animation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UISettings {
    pub font_size: u32,
    pub opacity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CacheDaemonSettings {
    pub enabled: bool,
}

impl Default for DevdotsSettings {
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

/// Load DEVdots settings.
pub fn load_devdots_settings() -> DevdotsSettings {
    let path = devdots_settings_path();
    match fs::read_to_string(&path) {
        Ok(text) => match toml::from_str(&text) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("warn: failed to parse {}: {}", path.display(), e);
                DevdotsSettings::default()
            }
        },
        Err(_) => DevdotsSettings::default(),
    }
}

/// Save DEVdots settings.
pub fn save_devdots_settings(settings: &DevdotsSettings) -> std::io::Result<()> {
    let path = devdots_settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(settings).expect("settings serialize");
    fs::write(path, text)
}

/// Colors from the matugen env file, with dark defaults.
#[derive(Debug, Clone, Default)]
pub struct ThemeColors {
    pub background: String,
    pub foreground: String,
    pub accent: String,
    pub muted: String,
    pub selected: String,
    pub card: String,
}

impl ThemeColors {
    pub fn current() -> Self {
        let path = colors_file();
        match fs::read_to_string(&path) {
            Ok(text) => Self::from_css(&text),
            Err(_) => Self::dark_default(),
        }
    }

    fn from_css(css: &str) -> Self {
        let mut theme = Self::dark_default();
        for line in css.lines() {
            let line = line.trim();
            let Some((name, value)) = line
                .strip_prefix("@define-color ")
                .and_then(|l| l.split_once(' '))
            else {
                continue;
            };
            let value = value.trim().trim_end_matches(';');
            match name {
                "bg" => theme.background = value.to_string(),
                "fg" => theme.foreground = value.to_string(),
                "fg-muted" => theme.muted = value.to_string(),
                "selected" | "border-color" => theme.accent = value.to_string(),
                "card-bg" => theme.card = value.to_string(),
                _ => {}
            }
        }
        theme
    }

    fn dark_default() -> Self {
        Self {
            background: "#160d11".into(),
            foreground: "#f8e4df".into(),
            accent: "#d46478".into(),
            muted: "#d4a8a2".into(),
            selected: "#35182c".into(),
            card: "#261420".into(),
        }
    }
}

/// Image item for DEVdots image shelf (uses quick-shelf's ImageManager but with DEVdots paths).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DevdotsImageItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub added_at: u64,
    pub width: i32,
    pub height: i32,
    pub size_bytes: u64,
}

/// DEVdots image manager with DEVdots-specific paths.
#[derive(Debug, Clone, Default)]
pub struct DevdotsImageManager {
    images: Vec<DevdotsImageItem>,
}

impl DevdotsImageManager {
    pub fn load() -> Self {
        let path = devdots_images_file();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(mut list) = serde_json::from_str::<Vec<DevdotsImageItem>>(&content) {
                    list.retain(|img| std::path::Path::new(&img.path).exists());
                    return Self { images: list };
                }
            }
        }
        let mgr = Self { images: Vec::new() };
        let _ = mgr.save();
        mgr
    }

    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let path = devdots_images_file();
        let json = serde_json::to_string_pretty(&self.images)?;
        fs::write(path, json)?;
        Ok(())
    }

    pub fn list(&self) -> &[DevdotsImageItem] {
        &self.images
    }

    pub fn count(&self) -> usize {
        self.images.len()
    }

    pub fn is_image_path(path: &std::path::Path) -> bool {
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let lower = ext.to_lowercase();
            matches!(
                lower.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "avif" | "ico"
            )
        } else {
            false
        }
    }

    pub fn add_from_path(
        &mut self,
        source_path: &std::path::Path,
    ) -> Result<DevdotsImageItem, Box<dyn std::error::Error>> {
        if !source_path.exists() {
            return Err(format!("File does not exist: {}", source_path.display()).into());
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let filename = source_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image.png");

        let ext = source_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png");

        let dest_filename = format!("{}_{}.{}", now, sanitize_filename(filename), ext);
        let dest_path = devdots_images_dir().join(&dest_filename);

        fs::copy(source_path, &dest_path)?;

        let size_bytes = fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0);
        let (width, height) = (0, 0);

        let item = DevdotsImageItem {
            id: format!("img_{}", now),
            name: filename.to_string(),
            path: dest_path.to_string_lossy().to_string(),
            added_at: now,
            width,
            height,
            size_bytes,
        };

        self.images.insert(0, item.clone());
        let _ = self.save();
        Ok(item)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        if let Some(pos) = self.images.iter().position(|img| img.id == id) {
            let removed = self.images.remove(pos);
            let _ = fs::remove_file(&removed.path);
            let _ = self.save();
            return true;
        }
        false
    }

    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.images.len() || to >= self.images.len() || from == to {
            return false;
        }
        let item = self.images.remove(from);
        self.images.insert(to, item);
        let _ = self.save();
        true
    }

    pub fn clear_all(&mut self) {
        for img in &self.images {
            let _ = fs::remove_file(&img.path);
        }
        self.images.clear();
        let _ = self.save();
    }

    pub fn copy_image_to_clipboard(path: &std::path::Path) {
        let _ = Command::new("wl-copy")
            .arg("--type")
            .arg("image/png")
            .stdin(fs::File::open(path).unwrap_or_else(|_| fs::File::open("/dev/null").unwrap()))
            .spawn();
    }

    pub fn copy_path_to_clipboard(path: &std::path::Path) {
        let p_str = path.to_string_lossy().to_string();
        let _ = Command::new("wl-copy").arg(&p_str).spawn();
    }

    pub fn open_image(path: &std::path::Path) {
        let _ = open::that(path);
    }

    pub fn start_external_drag(path: &std::path::Path, is_image: bool) -> String {
        let abs_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let uri = format!("file://{}", abs_path.to_string_lossy());

        let _ = Command::new("wl-copy")
            .arg("--type")
            .arg("text/uri-list")
            .arg(&uri)
            .spawn();

        if is_image {
            Self::copy_image_to_clipboard(&abs_path);
        }

        let drag_tools = ["ripdrag", "dragon", "dragon-drop"];
        for tool in drag_tools {
            if let Ok(path_var) = std::env::var("PATH") {
                for dir in path_var.split(':') {
                    let bin = std::path::Path::new(dir).join(tool);
                    if bin.is_file() {
                        let _ = Command::new(tool)
                            .arg("-x")
                            .arg("-A")
                            .arg(&abs_path)
                            .spawn();
                        return format!("Dragging via {} (or paste with Ctrl+V)", tool);
                    }
                }
            }
        }

        "Copied to clipboard (Ctrl+V into any app, install ripdrag for direct drag)".to_string()
    }
}

fn devdots_images_dir() -> PathBuf {
    let p = glib::user_data_dir().join("devdots").join("images");
    let _ = fs::create_dir_all(&p);
    p
}

fn devdots_images_file() -> PathBuf {
    devdots_images_dir().join("images.json")
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>()
}

// Re-export quick-shelf types for convenience
pub use quick_shelf::config::{
    colors_file, config_dir, config_file, data_dir, images_dir as qs_images_dir,
    images_file as qs_images_file, ipc_socket_path, shortcuts_file, style_file, themes_dir,
    ShelfConfig,
};
pub use quick_shelf::images::ImageManager;
pub use quick_shelf::shortcuts::ShortcutManager;
pub use quick_shelf::themes::list_available_themes;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_devdots_settings_round_trip() {
        let s = DevdotsSettings::default();
        let toml_str = toml::to_string(&s).unwrap();
        let back: DevdotsSettings = toml::from_str(&toml_str).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn recognizes_supported_image_extensions() {
        assert!(DevdotsImageManager::is_image_path(std::path::Path::new(
            "photo.png"
        )));
        assert!(DevdotsImageManager::is_image_path(std::path::Path::new(
            "photo.JPG"
        )));
        assert!(DevdotsImageManager::is_image_path(std::path::Path::new(
            "image.webp"
        )));
        assert!(DevdotsImageManager::is_image_path(std::path::Path::new(
            "vector.svg"
        )));
        assert!(!DevdotsImageManager::is_image_path(std::path::Path::new(
            "document.pdf"
        )));
        assert!(!DevdotsImageManager::is_image_path(std::path::Path::new(
            "script.sh"
        )));
    }

    #[test]
    fn sanitizes_file_names() {
        assert_eq!(sanitize_filename("my photo (1)!.png"), "myphoto1png");
        assert_eq!(sanitize_filename("valid-name_123"), "valid-name_123");
    }
}
