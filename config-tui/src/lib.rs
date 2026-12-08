//! DEVdots Configuration TUI Library

#![warn(clippy::all, clippy::pedantic, clippy::nursery)]

pub mod config;
pub mod config_mode;
pub mod images;
pub mod ipc;
pub mod shortcuts;
pub mod themes;
pub mod tui;

// Re-export quick-shelf types for convenience
pub use quick_shelf::config::{
    colors_file, config_dir, config_file, data_dir, images_dir as qs_images_dir,
    images_file as qs_images_file, ipc_socket_path, shortcuts_file, style_file, themes_dir,
    ShelfConfig, TuiLayout, TuiStyle,
};
pub use quick_shelf::images::ImageManager;
pub use quick_shelf::shortcuts::ShortcutManager;
pub use quick_shelf::themes::list_available_themes;
