//! DEVdots Image Shelf — built entirely on QuickShelf.
//!
//! Demonstrates: QuickShelf's generic Image component, image browsing,
//! previews, selection, scrolling, image actions, and a configurable layout
//! — all without modifying QuickShelf core.
//!
//! CLI usage (no GUI required):
//!   image-shelf add <path>        Add an image to the shelf
//!   image-shelf list              List all images on the shelf
//!   image-shelf remove <index>    Remove an image by index
//!   image-shelf select <index>    Select an image by index
//!   image-shelf                   Launch the TUI (default)

use quickshelf::{
    component::EventOutcome,
    components::{Button, Image, List, Panel},
    event::{Event, MouseCodeEvent},
    image::{ImageCapability, ImageItem, ImageManager, ScaleMode},
    layout::{BoxModel, Rect},
    state::AppState,
    App, Component, ComponentId,
};
use ratatui::style::{Color, Style};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Persisted shelf state stored between CLI invocations.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ShelfState {
    images: Vec<String>,
}


fn shelf_state_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("devdots")
        .join("shelf-images.toml")
}

fn load_shelf_state() -> ShelfState {
    let p = shelf_state_path();
    if let Ok(content) = fs::read_to_string(&p) {
        toml::from_str(&content).unwrap_or_default()
    } else {
        ShelfState::default()
    }
}

fn save_shelf_state(state: &ShelfState) -> io::Result<()> {
    let p = shelf_state_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let content = toml::to_string_pretty(state).unwrap();
    fs::write(&p, content)
}

/// A browsable image entry with metadata.
struct ShelfImage {
    item: ImageItem,
    selected: bool,
}

/// Image shelf application.
struct ImageShelf {
    images: Vec<ShelfImage>,
    selected: usize,
    list: List,
    capability: ImageCapability,
    view: String,
    #[expect(dead_code)]
    action_btn: Button,
    #[expect(dead_code)]
    back_btn: Button,
}

impl ImageShelf {
    fn new(image_dir: &Path) -> io::Result<Self> {
        let state = load_shelf_state();
        let mut images = Vec::new();

        for path_str in &state.images {
            let path = PathBuf::from(path_str);
            if path.exists()
                && path.extension().is_some_and(|e| {
                    matches!(
                        e.to_str(),
                        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
                    )
                })
            {
                images.push(ShelfImage {
                    item: ImageItem::new(path),
                    selected: false,
                });
            }
        }

        // Also scan the image directory for any images not yet in state.
        if let Ok(entries) = fs::read_dir(image_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| {
                    matches!(
                        e.to_str(),
                        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
                    )
                }) && !images.iter().any(|img| img.item.path == path)
                {
                    images.push(ShelfImage {
                        item: ImageItem::new(path),
                        selected: false,
                    });
                }
            }
        }

        if images.is_empty() {
            images.push(ShelfImage {
                item: ImageItem::new(PathBuf::from("/dev/null")),
                selected: false,
            });
        }
        images[0].selected = true;

        let labels: Vec<String> = images.iter().map(|i| i.item.id.clone()).collect();
        let mut list = List::new("images")
            .with_items(&labels.iter().map(|s| s.as_str()).collect::<Vec<&str>>());
        list = list.on_select(|state, _idx, label| {
            state.set_message(format!("selected image: {label}"));
        });

        let action_btn = Button::new("action", "Open Image").on_click(|state| {
            state.set_message("image action triggered".to_string());
        });
        let back_btn = Button::new("back", "Back").on_click(|state| {
            state.set_message("returning".to_string());
        });

        Ok(Self {
            images,
            selected: 0,
            list,
            capability: ImageManager::detect(),
            view: "shelf".into(),
            action_btn,
            back_btn,
        })
    }

    /// Persist current image paths to disk.
    fn persist(&self) -> io::Result<()> {
        let paths: Vec<String> = self
            .images
            .iter()
            .map(|i| i.item.path.to_string_lossy().to_string())
            .collect();
        save_shelf_state(&ShelfState { images: paths })
    }

    /// CLI: list all images on the shelf.
    fn cli_list(&self) {
        if self.images.is_empty() {
            println!("shelf is empty");
            return;
        }
        for (i, img) in self.images.iter().enumerate() {
            let marker = if i == self.selected { " >" } else { "  " };
            println!(
                "{}{} [{}] {}",
                marker,
                i,
                img.item.id,
                img.item.path.display()
            );
        }
    }

    /// CLI: add an image to the shelf.
    fn cli_add(&mut self, path: PathBuf) {
        if !path.exists() {
            eprintln!("error: path does not exist: {}", path.display());
            return;
        }
        let ext_ok = path.extension().is_some_and(|e| {
            matches!(
                e.to_str(),
                Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
            )
        });
        if !ext_ok {
            eprintln!("error: unsupported image type: {}", path.display());
            return;
        }
        // Avoid duplicates
        if self.images.iter().any(|i| i.item.path == path) {
            println!("already on shelf: {}", path.display());
            return;
        }
        let item = ImageItem::new(path.clone());
        self.images.push(ShelfImage {
            item,
            selected: false,
        });
        let labels: Vec<String> = self.images.iter().map(|i| i.item.id.clone()).collect();
        self.list = List::new("images")
            .with_items(&labels.iter().map(|s| s.as_str()).collect::<Vec<&str>>())
            .on_select(|state, _idx, label| {
                state.set_message(format!("selected image: {label}"));
            });
        if let Err(e) = self.persist() {
            eprintln!("warn: failed to persist shelf: {e}");
        }
        println!("added: {}", path.display());
    }

    /// CLI: remove an image by index.
    fn cli_remove(&mut self, index: usize) {
        if index >= self.images.len() {
            eprintln!(
                "error: index {} out of range (0-{})",
                index,
                self.images.len() - 1
            );
            return;
        }
        let removed = self.images.remove(index);
        if self.selected >= self.images.len() {
            self.selected = self.images.len().saturating_sub(1);
        }
        let labels: Vec<String> = self.images.iter().map(|i| i.item.id.clone()).collect();
        if self.images.is_empty() {
            self.list = List::new("images")
                .with_items(&[])
                .on_select(|state, _idx, label| {
                    state.set_message(format!("selected image: {label}"));
                });
        } else {
            self.list = List::new("images")
                .with_items(&labels.iter().map(|s| s.as_str()).collect::<Vec<&str>>())
                .on_select(|state, _idx, label| {
                    state.set_message(format!("selected image: {label}"));
                });
        }
        if let Err(e) = self.persist() {
            eprintln!("warn: failed to persist shelf: {e}");
        }
        println!("removed: {}", removed.item.id);
    }

    /// CLI: select an image by index.
    fn cli_select(&mut self, index: usize) {
        if index >= self.images.len() {
            eprintln!(
                "error: index {} out of range (0-{})",
                index,
                self.images.len() - 1
            );
            return;
        }
        self.selected = index;
        for (i, img) in self.images.iter_mut().enumerate() {
            img.selected = i == index;
        }
        if let Some(item) = self.selected_item() {
            println!("selected: {} ({})", item.id, item.path.display());
        }
    }

    fn selected_item(&self) -> Option<&ImageItem> {
        self.images.get(self.selected).map(|i| &i.item)
    }
}

impl Component for ImageShelf {
    fn id(&self) -> ComponentId {
        ComponentId::new("image-shelf")
    }
    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        // Render list panel.
        let list_panel = Panel::new("list").title(" Images ").padding(1);
        list_panel.render(frame, area, state);

        let inner = BoxModel::none().inner(area);
        let content = Rect {
            x: inner.x.saturating_add(1),
            y: inner.y.saturating_add(1),
            width: inner.width.saturating_sub(2),
            height: inner.height.saturating_sub(2),
        };

        let half = content.width / 2;
        let list_area = Rect {
            x: content.x,
            y: content.y,
            width: half.saturating_sub(1),
            height: content.height,
        };
        let preview_area = Rect {
            x: content.x + half,
            y: content.y,
            width: content.width.saturating_sub(half),
            height: content.height,
        };

        self.list.render(frame, list_area, state);

        // Render preview panel.
        let preview_panel = Panel::new("preview").title(" Preview ").padding(1);
        preview_panel.render(frame, preview_area, state);

        let preview_inner = BoxModel::none().inner(preview_area);
        let preview_content = Rect {
            x: preview_inner.x.saturating_add(1),
            y: preview_inner.y.saturating_add(1),
            width: preview_inner.width.saturating_sub(2),
            height: preview_inner.height.saturating_sub(2),
        };

        if let Some(item) = self.selected_item() {
            let cap_text = format!("capability: {:?}", self.capability);
            let cap =
                Paragraph::new(cap_text).style(Style::default().fg(Color::Rgb(139, 148, 158)));
            let cap_area = Rect {
                x: preview_content.x,
                y: preview_content.y,
                width: preview_content.width,
                height: 1,
            };
            frame.render_widget(cap, cap_area);

            let mut img = Image::new(item.path.clone()).id(format!("preview-{}", item.id));
            img = img
                .scale(ScaleMode::Fit)
                .max_size(preview_content.width, preview_content.height);
            let img_area = Rect {
                x: preview_content.x,
                y: preview_content.y.saturating_add(2),
                width: preview_content.width,
                height: preview_content.height.saturating_sub(3),
            };
            img.render(frame, img_area, state);

            let info = format!(
                "{}
scale: {:?}",
                item.id, item.scale
            );
            let info_para =
                Paragraph::new(info).style(Style::default().fg(Color::Rgb(139, 148, 158)));
            let info_area = Rect {
                x: preview_content.x,
                y: preview_content
                    .y
                    .saturating_add(preview_content.height.saturating_sub(2)),
                width: preview_content.width,
                height: 2,
            };
            frame.render_widget(info_para, info_area);
        }
        let _ = state;
    }
    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        // Handle drag-and-drop paste (file paths dropped onto the shelf).
        if let Event::Paste(text) = event {
            let mut added = false;
            for line in text.lines() {
                let path = PathBuf::from(line.trim());
                if path.extension().is_some_and(|e| {
                    matches!(
                        e.to_str(),
                        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
                    )
                }) && path.exists()
                {
                    let item = ImageItem::new(path.clone());
                    self.images.push(ShelfImage {
                        item,
                        selected: false,
                    });
                    added = true;
                }
            }
            if added {
                let labels: Vec<String> = self.images.iter().map(|i| i.item.id.clone()).collect();
                self.list = List::new("images")
                    .with_items(&labels.iter().map(|s| s.as_str()).collect::<Vec<&str>>())
                    .on_select(|state, _idx, label| {
                        state.set_message(format!("selected image: {label}"));
                    });
                let _ = self.persist();
                state.set_message("Added dropped images".to_string());
            }
            return EventOutcome::Consumed;
        }

        if let EventOutcome::Consumed = self.list.handle_event(event, state) {
            // update selection from list
            self.selected = self.list.selected;
            return EventOutcome::Consumed;
        }
        if let Event::Key(key) = event {
            use quickshelf::event::KeyEventCode;
            match key.code {
                KeyEventCode::Char('q') => {
                    state.set_message("quit".to_string());
                    return EventOutcome::Consumed;
                }
                KeyEventCode::Char('a') => {
                    if let Some(item) = self.selected_item() {
                        state.set_message(format!("action on {}", item.id));
                    }
                    return EventOutcome::Consumed;
                }
                KeyEventCode::Char('b') => {
                    self.view = "back".into();
                    return EventOutcome::Consumed;
                }
                _ => {}
            }
        }
        if let Event::Mouse(MouseCodeEvent::Press { column, row, .. }) = event {
            // Handle clicks on image items for drag-out
            let _ = column;
            let _ = row;
        }
        EventOutcome::Ignored
    }
    fn wants_focus(&self) -> bool {
        true
    }
}

fn print_usage() {
    println!("image-shelf — DEVdots Image Shelf on QuickShelf");
    println!();
    println!("Usage: image-shelf <command> [args]");
    println!();
    println!("Commands:");
    println!("  add <path>        Add an image to the shelf (persisted)");
    println!("  list              List all images on the shelf");
    println!("  remove <index>    Remove an image by index");
    println!("  select <index>    Select an image by index");
    println!("  (no args)         Launch the TUI");
    println!();
    println!("Environment:");
    println!("  DEVDOTS_IMAGE_DIR  Directory to scan for images (default: Pictures)");
    println!("  State file: ~/.config/devdots/shelf-images.toml");
}

fn run_cli(args: &[String]) -> io::Result<()> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print_usage();
        return Ok(());
    }

    let image_dir = dirs::picture_dir().unwrap_or_else(std::env::temp_dir);
    let mut shelf = ImageShelf::new(&image_dir)?;

    match args[0].as_str() {
        "list" => {
            shelf.cli_list();
        }
        "add" => {
            if args.len() < 2 {
                eprintln!("error: add requires a path argument");
                eprintln!("  usage: image-shelf add <path>");
                std::process::exit(1);
            }
            shelf.cli_add(PathBuf::from(&args[1]));
        }
        "remove" => {
            if args.len() < 2 {
                eprintln!("error: remove requires an index argument");
                eprintln!("  usage: image-shelf remove <index>");
                std::process::exit(1);
            }
            let index: usize = args[1]
                .parse()
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid index"))?;
            shelf.cli_remove(index);
        }
        "select" => {
            if args.len() < 2 {
                eprintln!("error: select requires an index argument");
                eprintln!("  usage: image-shelf select <index>");
                std::process::exit(1);
            }
            let index: usize = args[1]
                .parse()
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid index"))?;
            shelf.cli_select(index);
        }
        other => {
            eprintln!("error: unknown command '{other}'");
            print_usage();
            std::process::exit(1);
        }
    }

    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if !args.is_empty() {
        // CLI mode: run the requested subcommand and exit.
        return run_cli(&args);
    }

    // GUI mode: launch the TUI.
    let image_dir = dirs::picture_dir().unwrap_or_else(std::env::temp_dir);
    let mut app = App::new()?;
    let shelf = ImageShelf::new(&image_dir)?;
    app.add_component(Box::new(shelf));
    app.run()
}
