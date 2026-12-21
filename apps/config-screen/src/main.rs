//! DEVdots configuration screen and its headless command interface.

use quickshelf::{
    components::{Input, List, Panel},
    event::{KeyEventCode, MouseButton, MouseCodeEvent},
    state::AppState,
    storage, App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Gui,
    Defaults,
    Themes,
}

impl Section {
    const ALL: [Self; 3] = [Self::Gui, Self::Defaults, Self::Themes];

    fn label(self) -> &'static str {
        match self {
            Self::Gui => "GUI",
            Self::Defaults => "Defaults",
            Self::Themes => "Themes",
        }
    }

    fn fields(self) -> &'static [(usize, &'static str)] {
        match self {
            Self::Gui => &[(1, "Font"), (4, "Wallpaper path")],
            Self::Defaults => &[(2, "Default terminal"), (3, "Default editor")],
            Self::Themes => &[],
        }
    }
}

struct ConfigScreen {
    original: UserConfig,
    section: Section,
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
        fields[1].focused = true;
        let mut themes = List::new("themes").with_items(&THEMES);
        themes.focused = true;
        themes.selected = THEMES
            .iter()
            .position(|&theme| theme == original.theme)
            .unwrap_or(0);
        Ok(Self {
            original,
            section: Section::Gui,
            fields,
            themes,
            focus: 1,
        })
    }

    fn focus(&mut self, index: usize) {
        self.fields[self.focus].focused = false;
        self.focus = index;
        self.fields[index].focused = true;
    }

    fn switch_section(&mut self, section: Section) {
        self.section = section;
        if let Some(&(index, _)) = section.fields().first() {
            self.focus(index);
        }
    }

    fn field_rows(&self, body: Rect) -> impl Iterator<Item = (usize, &'static str, Rect)> {
        let fields = self.section.fields();
        let focused = fields
            .iter()
            .position(|&(index, _)| index == self.focus)
            .unwrap_or(0);
        let count = usize::from((body.height / 4).max(1));
        let start = focused.saturating_sub(count - 1);
        fields
            .iter()
            .skip(start)
            .take(count)
            .enumerate()
            .map(move |(row, &(index, label))| {
                let offset = row as u16 * 4;
                (
                    index,
                    label,
                    Rect::new(
                        body.x,
                        body.y + offset,
                        body.width,
                        body.height.saturating_sub(offset).min(4),
                    ),
                )
            })
    }

    fn save_with_feedback(&mut self, state: &mut AppState) -> EventOutcome {
        state.set_message(match self.save() {
            Ok(()) => "Configuration saved".into(),
            Err(error) => error.to_string(),
        });
        EventOutcome::Consumed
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
    Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .margin(1)
    .split(area)
}

fn theme_layout(body: Rect) -> std::rc::Rc<[Rect]> {
    Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(body)
}

fn tabs(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::horizontal([Constraint::Ratio(1, 4); 4]).split(Rect {
        height: area.height.min(1),
        ..area
    })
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
        let layout = sections(area);
        let tab_areas = tabs(layout[0]);
        for (section, &tab) in Section::ALL.iter().zip(tab_areas.iter()) {
            let style = if *section == self.section {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray).bg(Color::DarkGray)
            };
            frame.render_widget(Paragraph::new(section.label()).centered().style(style), tab);
        }
        frame.render_widget(
            Paragraph::new("Save")
                .centered()
                .style(Style::default().fg(Color::LightCyan)),
            tab_areas[3],
        );

        let body = layout[1];
        if self.section == Section::Themes {
            let theme_areas = theme_layout(body);
            frame.render_widget(
                Paragraph::new(format!("Theme: {}", self.fields[0].value)),
                theme_areas[0],
            );
            self.themes.render(frame, theme_areas[1], state);
        } else {
            for (index, label, area) in self.field_rows(body) {
                let label_area = Rect {
                    height: area.height.min(1),
                    ..area
                };
                let marker = if index == self.focus { "› " } else { "  " };
                frame.render_widget(Paragraph::new(format!("{marker}{label}")), label_area);
                if area.height > 1 {
                    self.fields[index].render(
                        frame,
                        Rect::new(area.x, area.y + 1, area.width, area.height - 1),
                        state,
                    );
                }
            }
        }
        let hint = if self.section == Section::Themes {
            "F1–F3 Sections   ↑↓ Browse   Enter Select   Ctrl+S Save   Esc Close"
        } else {
            "F1–F3 Sections   Tab / Shift+Tab Fields   Ctrl+S Save   Esc Close"
        };
        frame.render_widget(
            Paragraph::new(if state.message.is_empty() {
                hint
            } else {
                &state.message
            }),
            layout[2],
        );
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        let layout = sections(state.dims);
        let click = clicked(event);
        let tab =
            click.and_then(|point| tabs(layout[0]).iter().position(|area| area.contains(point)));
        let key = match event {
            Event::Key(key) => Some(key),
            _ => None,
        };
        let code = key.map(|key| &key.code);
        state.clear_message();
        if tab == Some(3)
            || key.is_some_and(|key| key.modifiers.ctrl && key.code == KeyEventCode::Char('s'))
        {
            return self.save_with_feedback(state);
        }
        if code == Some(&KeyEventCode::Esc) {
            state.running = false;
            return EventOutcome::Consumed;
        }
        let section = match code {
            Some(KeyEventCode::F(number @ 1..=3)) => Some(usize::from(*number - 1)),
            _ => tab,
        };
        if let Some(section) = section.and_then(|index| Section::ALL.get(index)) {
            self.switch_section(*section);
            return EventOutcome::Consumed;
        }

        let body = layout[1];
        if self.section == Section::Themes {
            let list = theme_layout(body)[1].inner(ratatui::layout::Margin::new(1, 1));
            let offset = self
                .themes
                .selected
                .saturating_sub(usize::from(list.height.saturating_sub(1)));
            if let Some(point) = click {
                if !list.contains(point) {
                    return EventOutcome::Ignored;
                }
                let index = offset + usize::from(point.y - list.y);
                if index >= THEMES.len() {
                    return EventOutcome::Ignored;
                }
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
                state.set_message(format!("Selected {theme}. Ctrl+S to save."));
            }
        } else if let Some(point) = click {
            let target = self
                .field_rows(body)
                .find(|(_, _, area)| area.contains(point))
                .map(|(index, _, _)| index);
            let Some(index) = target else {
                return EventOutcome::Ignored;
            };
            self.focus(index);
        } else if matches!(
            code,
            Some(KeyEventCode::Tab | KeyEventCode::BackTab | KeyEventCode::Enter)
        ) {
            let fields = self.section.fields();
            let position = fields
                .iter()
                .position(|&(index, _)| index == self.focus)
                .unwrap_or(0);
            let step = if code == Some(&KeyEventCode::BackTab) {
                fields.len() - 1
            } else {
                1
            };
            self.focus(fields[(position + step) % fields.len()].0);
        } else {
            return self.fields[self.focus].handle_event(event, state);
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
