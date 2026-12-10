//! DEVdots Image Shelf — built entirely on QuickShelf.
//!
//! Demonstrates: QuickShelf's generic Image component, image browsing,
//! previews, selection, scrolling, image actions, and a configurable layout
//! — all without modifying QuickShelf core.

use quickshelf::{
    components::{Button, Image, List, Panel},
    image::{ImageCapability, ImageItem, ImageManager, ScaleMode},
    layout::{BoxModel, Rect},
    state::AppState,
    App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::style::{Color, Style};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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
        let mut images = Vec::new();
        if let Ok(entries) = fs::read_dir(image_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| {
                    matches!(
                        e.to_str(),
                        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
                    )
                }) {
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

    fn selected_item(&self) -> Option<&ImageItem> {
        self.images.get(self.selected).map(|i| &i.item)
    }
}

impl Component for ImageShelf {
    fn id(&self) -> ComponentId {
        ComponentId::new("image-shelf")
    }
    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        let outer = BoxModel::none().inner(area);
        let half = outer.width / 2;
        let list_area = Rect {
            x: outer.x,
            y: outer.y,
            width: half.saturating_sub(1),
            height: outer.height,
        };
        let preview_area = Rect {
            x: outer.x + half,
            y: outer.y,
            width: outer.width.saturating_sub(half),
            height: outer.height,
        };

        // Image list panel
        let list_panel = Panel::new("list").title(" Images ").padding(1);
        let _ = list_panel;
        self.list.render(frame, list_area, state);

        // Preview panel
        let preview_panel = Panel::new("preview").title(" Preview ").padding(1);
        let _ = preview_panel;
        if let Some(item) = self.selected_item() {
            let mut img = Image::new(item.path.clone()).id(format!("preview-{}", item.id));
            img = img
                .scale(ScaleMode::Fit)
                .max_size(preview_area.width, preview_area.height);
            let cap_text = format!("capability: {:?}", self.capability);
            let cap =
                Paragraph::new(cap_text).style(Style::default().fg(Color::Rgb(139, 148, 158)));
            let cap_area = Rect {
                x: preview_area.x,
                y: preview_area.y,
                width: preview_area.width,
                height: 1,
            };
            frame.render_widget(cap, cap_area);
            let img_area = Rect {
                x: preview_area.x,
                y: preview_area.y + 2,
                width: preview_area.width,
                height: preview_area.height.saturating_sub(3),
            };
            img.render(frame, img_area, state);
            if let Some(_detail) = self.images.get(self.selected) {
                let info = format!("{}\nscale: {:?}", item.id, item.scale);
                let info_para =
                    Paragraph::new(info).style(Style::default().fg(Color::Rgb(139, 148, 158)));
                let info_area = Rect {
                    x: preview_area.x,
                    y: preview_area.y + preview_area.height.saturating_sub(2),
                    width: preview_area.width,
                    height: 2,
                };
                frame.render_widget(info_para, info_area);
            }
        }
        let _ = state;
    }
    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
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
        EventOutcome::Ignored
    }
    fn wants_focus(&self) -> bool {
        true
    }
}

fn main() -> io::Result<()> {
    let image_dir = dirs::picture_dir().unwrap_or_else(std::env::temp_dir);
    let mut app = App::new()?;
    let shelf = ImageShelf::new(&image_dir)?;
    app.add_component(Box::new(shelf));
    app.run()
}
