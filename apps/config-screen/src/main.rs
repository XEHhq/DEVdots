//! DEVdots configuration screen and its headless command interface.

use quickshelf::{
    components::{Button, Input, List, Panel},
    event::{KeyEventCode, MouseButton, MouseCodeEvent},
    state::AppState,
    storage, App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Direction, Layout, Position, Rect},
    widgets::Paragraph,
    Frame,
};
use serde::{Deserialize, Serialize};
use std::{io, path::PathBuf};

const KEYS: [&str; 5] = ["theme", "font", "terminal", "editor", "wallpaper"];
const THEMES: [&str; 7] = [
    "catppuccin",
    "tokyonight",
    "nord",
    "dracula",
    "gruvbox",
    "everforest",
    "rose-pine",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct UserConfig {
    theme: String,
    font: String,
    terminal: String,
    editor: String,
    wallpaper: String,
}

impl UserConfig {
    fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("devdots/config-screen.toml")
    }

    fn load() -> io::Result<Self> {
        storage::load(&Self::path())
    }

    fn values(&self) -> [&str; 5] {
        [
            &self.theme,
            &self.font,
            &self.terminal,
            &self.editor,
            &self.wallpaper,
        ]
    }

    fn set(&mut self, index: usize, value: String) {
        *[
            &mut self.theme,
            &mut self.font,
            &mut self.terminal,
            &mut self.editor,
            &mut self.wallpaper,
        ][index] = value;
    }
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            theme: "catppuccin".into(),
            font: "JetBrainsMono Nerd Font".into(),
            terminal: "kitty".into(),
            editor: "nano".into(),
            wallpaper: String::new(),
        }
    }
}

#[derive(Clone, Copy)]
enum View {
    Main,
    Fields,
    Themes,
}

struct ConfigScreen {
    original: UserConfig,
    view: View,
    fields: Vec<Input>,
    themes: List,
    focus: usize,
}

impl ConfigScreen {
    fn new() -> io::Result<Self> {
        let original = UserConfig::load()?;
        let mut fields: Vec<_> = KEYS
            .iter()
            .zip(original.values())
            .map(|(&key, value)| {
                let mut field = Input::new(key).placeholder("value");
                field.value = value.into();
                field.cursor = value.len();
                field
            })
            .collect();
        fields[0].focused = true;
        let mut themes = List::new("themes").with_items(&THEMES);
        themes.focused = true;
        themes.selected = THEMES
            .iter()
            .position(|&theme| theme == original.theme)
            .unwrap_or(0);
        Ok(Self {
            original,
            view: View::Main,
            fields,
            themes,
            focus: 0,
        })
    }

    fn focus(&mut self, index: usize) {
        self.fields[self.focus].focused = false;
        self.focus = index;
        self.fields[index].focused = true;
    }

    fn visible_fields(&self, area: Rect) -> (usize, usize) {
        let count = usize::from((area.height / 4).max(1)).min(self.fields.len());
        let start = self.focus.saturating_sub(count - 1);
        (start, count)
    }

    fn save(&mut self) -> io::Result<()> {
        let previous = self.original.values();
        let changes = self
            .fields
            .iter()
            .enumerate()
            .filter(|(index, field)| field.value != previous[*index])
            .map(|(index, field)| (index, field.value.clone()));
        self.original = save_changes(changes)?;
        for (field, value) in self.fields.iter_mut().zip(self.original.values()) {
            field.value = value.into();
            field.cursor = value.len();
        }
        Ok(())
    }
}

fn save_changes(changes: impl IntoIterator<Item = (usize, String)>) -> io::Result<UserConfig> {
    storage::update(&UserConfig::path(), |config: &mut UserConfig| {
        for (index, value) in changes {
            config.set(index, value);
        }
        Ok(config.clone())
    })
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn key_index(key: &str) -> io::Result<usize> {
    KEYS.iter()
        .position(|&candidate| candidate == key)
        .ok_or_else(|| invalid(format!("unknown config key '{key}'")))
}

fn sections(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(area)
}

fn rows(area: Rect, count: usize, height: u16) -> std::rc::Rc<[Rect]> {
    let mut constraints = vec![Constraint::Length(height); count];
    constraints.push(Constraint::Min(0));
    Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(area)
}

fn clicked(event: &Event) -> Option<Position> {
    match event {
        Event::Mouse(MouseCodeEvent::Press {
            button: MouseButton::Left,
            column,
            row,
        }) => Some(Position::new(*column, *row)),
        _ => None,
    }
}

impl Component for ConfigScreen {
    fn id(&self) -> ComponentId {
        ComponentId::new("config-screen")
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        Panel::new("config")
            .title(" DEVdots Configuration ")
            .render(frame, area, state);
        let sections = sections(area);
        let body = sections[0];
        match self.view {
            View::Main => {
                for ((label, id), &area) in [
                    ("Edit fields (1)", "fields"),
                    ("Choose theme (2)", "themes"),
                    ("Save (Ctrl+S)", "save"),
                ]
                .into_iter()
                .zip(rows(body, 3, 3).iter())
                {
                    Button::new(id, label).render(frame, area, state);
                }
            }
            View::Fields => {
                let (start, count) = self.visible_fields(body);
                for ((&key, field), &area) in KEYS
                    .iter()
                    .zip(&self.fields)
                    .skip(start)
                    .take(count)
                    .zip(rows(body, count, 4).iter())
                {
                    let line = Rect {
                        height: area.height.min(1),
                        ..area
                    };
                    frame.render_widget(Paragraph::new(key), line);
                    let input_area = Rect {
                        y: area.y.saturating_add(line.height),
                        height: area.height.saturating_sub(line.height),
                        ..area
                    };
                    field.render(frame, input_area, state);
                }
            }
            View::Themes => self.themes.render(frame, body, state),
        }
        let hint = match self.view {
            View::Main => "1 Fields   2 Themes   Ctrl+S Save   q Quit",
            View::Fields => "Tab / Shift+Tab Switch field   Ctrl+S Save   Esc Back",
            View::Themes => "↑↓ Browse   Enter Choose   Ctrl+S Save   Esc Back",
        };
        let message = if state.message.is_empty() {
            hint
        } else {
            &state.message
        };
        frame.render_widget(Paragraph::new(message), sections[1]);
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        let body = sections(state.dims)[0];
        let click = clicked(event);
        let key = match event {
            Event::Key(key) => Some(key),
            _ => None,
        };
        let code = key.map(|key| &key.code);
        state.clear_message();
        if key.is_some_and(|key| key.modifiers.ctrl && key.code == KeyEventCode::Char('s')) {
            state.set_message(match self.save() {
                Ok(()) => "Configuration saved".into(),
                Err(error) => error.to_string(),
            });
            return EventOutcome::Consumed;
        }
        if code == Some(&KeyEventCode::Esc) {
            self.view = View::Main;
            return EventOutcome::Consumed;
        }

        match self.view {
            View::Main => {
                let row = click.and_then(|point| {
                    rows(body, 3, 3)[..3]
                        .iter()
                        .position(|area| area.contains(point))
                });
                match (code, row) {
                    (Some(KeyEventCode::Char('1')), _) | (_, Some(0)) => self.view = View::Fields,
                    (Some(KeyEventCode::Char('2')), _) | (_, Some(1)) => self.view = View::Themes,
                    (_, Some(2)) => {
                        state.set_message(match self.save() {
                            Ok(()) => "Configuration saved".into(),
                            Err(error) => error.to_string(),
                        });
                    }
                    (Some(KeyEventCode::Char('q')), _) => state.running = false,
                    _ => return EventOutcome::Ignored,
                }
            }
            View::Fields => {
                let (start, count) = self.visible_fields(body);
                if let Some(index) = click.and_then(|point| {
                    rows(body, count, 4)[..count]
                        .iter()
                        .position(|area| area.contains(point))
                }) {
                    self.focus(start + index);
                } else {
                    match code {
                        Some(KeyEventCode::Tab | KeyEventCode::Enter) => {
                            self.focus((self.focus + 1) % KEYS.len())
                        }
                        Some(KeyEventCode::BackTab) => {
                            self.focus((self.focus + KEYS.len() - 1) % KEYS.len())
                        }
                        _ if click.is_some() => return EventOutcome::Ignored,
                        _ => return self.fields[self.focus].handle_event(event, state),
                    }
                }
            }
            View::Themes => {
                let list = body.inner(ratatui::layout::Margin::new(1, 1));
                let offset = self
                    .themes
                    .selected
                    .saturating_sub(usize::from(list.height.saturating_sub(1)));
                let index = click
                    .filter(|point| list.contains(*point))
                    .map(|point| offset + usize::from(point.y - list.y));
                if let Some(index) = index.filter(|&index| index < THEMES.len()) {
                    self.themes.selected = index;
                } else if code != Some(&KeyEventCode::Enter) {
                    if matches!(event, Event::Mouse(MouseCodeEvent::Press { .. })) {
                        return EventOutcome::Ignored;
                    }
                    return self.themes.handle_event(event, state);
                }
                if let Some(theme) = self.themes.selected_item() {
                    self.fields[0].value = theme.into();
                    self.fields[0].cursor = theme.len();
                    self.view = View::Main;
                    state.set_message(format!("Selected {theme}. Ctrl+S to save."));
                }
            }
        }
        EventOutcome::Consumed
    }

    fn wants_focus(&self) -> bool {
        true
    }
}

fn run_cli(args: &[String]) -> io::Result<()> {
    match args {
        [help] if matches!(help.as_str(), "-h" | "--help") => {
            println!("Usage: config-screen [list | get KEY | set KEY VALUE [KEY VALUE ...] | themes | theme NAME]");
            println!("Keys: {}", KEYS.join(", "));
        }
        [command] if command == "list" => {
            for (key, value) in KEYS.iter().zip(UserConfig::load()?.values()) {
                println!("{key}: {value}");
            }
        }
        [command, key] if command == "get" => {
            println!("{}", UserConfig::load()?.values()[key_index(key)?]);
        }
        [command, pairs @ ..] if command == "set" && pairs.len() >= 2 && pairs.len() % 2 == 0 => {
            let changes = pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| Ok((key_index(&pair[0])?, pair[1].clone())))
                .collect::<io::Result<Vec<_>>>()?;
            save_changes(changes)?;
        }
        [command] if command == "themes" => {
            println!("{}", THEMES.join("\n"));
        }
        [command, theme] if command == "theme" && THEMES.contains(&theme.as_str()) => {
            save_changes([(0, theme.clone())])?;
        }
        [command, theme] if command == "theme" => {
            return Err(invalid(format!("unknown theme '{theme}'")))
        }
        _ => return Err(invalid("invalid arguments. Run config-screen --help")),
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        return run_cli(&args);
    }
    let mut app = App::new()?;
    app.add_component(Box::new(ConfigScreen::new()?));
    app.run()
}
