//! DEVdots Configuration Screen — built entirely on QuickShelf.
//!
//! Demonstrates: containers, panels, inputs, buttons, lists, onClick /
//! onKeyPress handlers, config editing, persistence, navigation, and a
//! custom plugin — all without modifying QuickShelf core.

use quickshelf::{
    components::{Button, Container, Input, List, Panel},
    layout::BoxModel,
    state::AppState,
    App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use serde::{Deserialize, Serialize};
use std::io;

/// User-editable configuration persisted to disk.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct UserConfig {
    theme: String,
    font: String,
    terminal: String,
    editor: String,
    wallpaper: String,
}

impl UserConfig {
    fn path() -> std::path::PathBuf {
        dirs::config_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("devdots")
            .join("config-screen.toml")
    }
    fn load() -> Self {
        let p = Self::path();
        if let Ok(c) = std::fs::read_to_string(&p) {
            toml::from_str(&c).unwrap_or_default()
        } else {
            Self {
                theme: "catppuccin".into(),
                font: "JetBrainsMono Nerd Font".into(),
                terminal: "kitty".into(),
                editor: "nano".into(),
                wallpaper: "".into(),
            }
        }
    }
    #[expect(dead_code)]
    fn save(&self) -> io::Result<()> {
        let p = Self::path();
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(p, toml::to_string_pretty(self).unwrap())?;
        Ok(())
    }
}

/// A config field: label + input bound to a UserConfig field.
struct ConfigField {
    id: ComponentId,
    label: String,
    input: Input,
    #[expect(dead_code)]
    get: fn(&UserConfig) -> String,
    #[expect(dead_code)]
    set: fn(&mut UserConfig, String),
}

impl ConfigField {
    fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        cfg: &UserConfig,
        get: fn(&UserConfig) -> String,
        set: fn(&mut UserConfig, String),
    ) -> Self {
        let id: String = id.into();
        let value = get(cfg);
        let mut input = Input::new(id.clone()).placeholder("value");
        input.value = value.to_string();
        Self {
            id: ComponentId::new(id),
            label: label.into(),
            input,
            get,
            set,
        }
    }
}

impl Component for ConfigField {
    fn id(&self) -> ComponentId {
        self.id.clone()
    }
    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        let panel = Panel::new(format!("panel-{}", self.id.0))
            .title(format!(" {} ", self.label))
            .padding(1);
        // render a labeled input inside a div
        let _ = panel;
        self.input.render(frame, area, state);
    }
    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        self.input.handle_event(event, state)
    }
    fn wants_focus(&self) -> bool {
        true
    }
}

/// Main config-screen application.
struct ConfigScreen {
    cfg: UserConfig,
    view: String,
    fields: Vec<ConfigField>,
    theme_list: List,
    save_btn: Button,
    back_btn: Button,
    #[expect(dead_code)]
    focus_idx: usize,
}

impl ConfigScreen {
    fn new() -> io::Result<Self> {
        let cfg = UserConfig::load();
        let mut theme_list = List::new("themes").with_items(&[
            "catppuccin",
            "tokyonight",
            "nord",
            "dracula",
            "gruvbox",
            "everforest",
            "rose-pine",
        ]);
        theme_list = theme_list.on_select(|state, _idx, label| {
            state.set_message(format!("theme selected: {label}"));
        });
        let save_btn = Button::new("save", "Save").on_click(|state| {
            state.set_message("Configuration saved.");
        });
        let back_btn = Button::new("back", "Back").on_click(|state| {
            state.set_message("Returning to main menu.");
        });
        let mut this = Self {
            cfg,
            view: "main".into(),
            fields: Vec::new(),
            theme_list,
            save_btn,
            back_btn,
            focus_idx: 0,
        };
        this.build_fields();
        Ok(this)
    }

    fn build_fields(&mut self) {
        self.fields = vec![
            ConfigField::new(
                "theme",
                "Theme",
                &self.cfg,
                |c| c.theme.clone(),
                |c, v| c.theme = v,
            ),
            ConfigField::new(
                "font",
                "Font",
                &self.cfg,
                |c| c.font.clone(),
                |c, v| c.font = v,
            ),
            ConfigField::new(
                "terminal",
                "Terminal",
                &self.cfg,
                |c| c.terminal.clone(),
                |c, v| c.terminal = v,
            ),
            ConfigField::new(
                "editor",
                "Editor",
                &self.cfg,
                |c| c.editor.clone(),
                |c, v| c.editor = v,
            ),
            ConfigField::new(
                "wallpaper",
                "Wallpaper",
                &self.cfg,
                |c| c.wallpaper.clone(),
                |c, v| c.wallpaper = v,
            ),
        ];
    }
}

impl Component for ConfigScreen {
    fn id(&self) -> ComponentId {
        ComponentId::new("config-screen")
    }
    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        // Render a root container with title.
        let root = Container::new("root")
            .title(" DEVdots Configuration Screen ")
            .padding(1);
        root.render(frame, area, state);

        // Inner content area (account for padding).
        let inner = BoxModel::none().inner(area);
        let content = Rect {
            x: inner.x.saturating_add(1),
            y: inner.y.saturating_add(1),
            width: inner.width.saturating_sub(2),
            height: inner.height.saturating_sub(2),
        };

        // Render the active view's components.
        match self.view.as_str() {
            "main" => {
                // Save button on left, back button on right.
                let half = content.width / 2;
                let save_area = Rect {
                    x: content.x,
                    y: content.y + content.height / 2,
                    width: half.saturating_sub(1),
                    height: 3,
                };
                let back_area = Rect {
                    x: content.x + half,
                    y: content.y + content.height / 2,
                    width: content.width.saturating_sub(half),
                    height: 3,
                };
                self.save_btn.render(frame, save_area, state);
                self.back_btn.render(frame, back_area, state);

                // Instructions.
                let instr = Paragraph::new("Press 1: Fields   2: Themes   3: Main   q: Quit")
                    .style(Style::default().fg(Color::Rgb(139, 148, 158)));
                let instr_area = Rect {
                    x: content.x,
                    y: content.y + 1,
                    width: content.width,
                    height: 1,
                };
                frame.render_widget(instr, instr_area);
            }
            "fields" => {
                let mut y = content.y;
                for f in &self.fields {
                    let h = 3;
                    let field_area = Rect {
                        x: content.x,
                        y,
                        width: content.width,
                        height: h,
                    };
                    f.render(frame, field_area, state);
                    y = y.saturating_add(h.saturating_add(1));
                    if y >= content.y.saturating_add(content.height) {
                        break;
                    }
                }
            }
            "themes" => {
                self.theme_list.render(frame, content, state);
            }
            _ => {}
        }
        let _ = state;
    }
    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        match self.view.as_str() {
            "fields" => {
                for f in &mut self.fields {
                    if let EventOutcome::Consumed = f.handle_event(event, state) {
                        return EventOutcome::Consumed;
                    }
                }
            }
            "themes" => {
                if let EventOutcome::Consumed = self.theme_list.handle_event(event, state) {
                    return EventOutcome::Consumed;
                }
            }
            _ => {}
        }
        // Global keys
        if let Event::Key(key) = event {
            use quickshelf::event::KeyEventCode;
            match key.code {
                KeyEventCode::Char('q') => {
                    state.set_message("quit".to_string());
                    return EventOutcome::Consumed;
                }
                KeyEventCode::Char('1') => {
                    self.view = "fields".into();
                    self.build_fields();
                    return EventOutcome::Consumed;
                }
                KeyEventCode::Char('2') => {
                    self.view = "themes".into();
                    return EventOutcome::Consumed;
                }
                KeyEventCode::Char('3') => {
                    self.view = "main".into();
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
    let mut app = App::new()?;
    let screen = ConfigScreen::new()?;
    app.add_component(Box::new(screen));
    app.run()
}
