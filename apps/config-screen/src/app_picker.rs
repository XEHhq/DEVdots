use crate::settings::validate;
use devdots_desktop_apps::DesktopApp;
use devdots_desktop_panes::{action_label, pane};
use quickshelf::{
    event::{KeyEventCode as Key, MouseButton, MouseCodeEvent as Mouse},
    AppState, Component, Event, Input,
};
use ratatui::{
    layout::{Constraint, Layout, Margin, Position, Rect},
    style::{Modifier, Style},
    widgets::{Clear, Paragraph},
    Frame,
};
use std::{env, os::unix::fs::PermissionsExt};

#[derive(Clone, Copy)]
pub(super) enum Role {
    Terminal,
    Editor,
    Browser,
    Files,
}

impl Role {
    pub fn for_field(index: usize) -> Option<Self> {
        match index {
            1 => Some(Self::Terminal),
            2 => Some(Self::Editor),
            4 => Some(Self::Browser),
            5 => Some(Self::Files),
            _ => None,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Terminal => "Choose terminal",
            Self::Editor => "Choose editor",
            Self::Browser => "Choose default browser",
            Self::Files => "Choose file manager",
        }
    }

    fn matches(self, app: &DesktopApp) -> bool {
        let (category, mime) = match self {
            Self::Terminal => ("TerminalEmulator", ""),
            Self::Editor => ("TextEditor", "text/plain"),
            Self::Browser => ("WebBrowser", "x-scheme-handler/https"),
            Self::Files => ("FileManager", "inode/directory"),
        };
        app.categories.iter().any(|value| value == category)
            || app.mime_types.iter().any(|value| value == mime)
    }

    fn commands(self) -> &'static [&'static str] {
        match self {
            Self::Terminal => &["kitty", "foot", "alacritty", "wezterm", "ghostty", "xterm"],
            Self::Editor => &["nano", "micro", "nvim", "vim", "hx", "vi", "emacs"],
            Self::Files => &[
                "nautilus", "thunar", "dolphin", "nemo", "pcmanfm", "ranger", "yazi",
            ],
            Self::Browser => &[],
        }
    }
}

fn executable(name: &str) -> bool {
    env::var_os("PATH").is_some_and(|path| {
        env::split_paths(&path).any(|dir| {
            std::fs::metadata(dir.join(name))
                .is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
        })
    })
}

struct OptionRow {
    label: String,
    value: String,
    recommended: bool,
}

pub(super) struct Picker {
    index: usize,
    role: Role,
    options: Vec<OptionRow>,
    selected: usize,
    current: String,
    search: Input,
    custom: Option<Input>,
    all: bool,
    error: Option<String>,
}

pub(super) enum Outcome {
    Active,
    Cancel,
    Select(String),
}

fn field(id: &str) -> Input {
    let mut input = Input::new(id);
    input.focused = true;
    input
}

fn layout(area: Rect) -> (Rect, std::rc::Rc<[Rect]>) {
    let outer = area.inner(Margin::new(2, 1));
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(outer.inner(Margin::new(2, 1)));
    (outer, rows)
}

impl Picker {
    pub fn new(index: usize, role: Role, current: &str, catalog: &[DesktopApp]) -> Self {
        let mut options: Vec<_> = catalog
            .iter()
            .filter(|app| validate(index, &app.id).is_ok())
            .map(|app| OptionRow {
                recommended: role.matches(app),
                label: app.name.clone(),
                value: app.id.clone(),
            })
            .collect();
        for &command in role.commands() {
            if command == current || executable(command) {
                options.push(OptionRow {
                    label: command.into(),
                    value: command.into(),
                    recommended: true,
                });
            }
        }
        let all = !options
            .iter()
            .any(|app| app.recommended || app.value == current);
        let mut picker = Self {
            index,
            role,
            options,
            selected: 0,
            current: current.into(),
            search: field("app-search"),
            custom: None,
            all,
            error: None,
        };
        picker.selected = picker
            .visible()
            .iter()
            .position(|app| app.value == current)
            .unwrap_or(0);
        picker
    }

    fn visible(&self) -> Vec<&OptionRow> {
        let query = self.search.value.to_lowercase();
        self.options
            .iter()
            .filter(|app| {
                (self.all || app.recommended || app.value == self.current)
                    && query.split_whitespace().all(|word| {
                        app.label.to_lowercase().contains(word)
                            || app.value.to_lowercase().contains(word)
                    })
            })
            .collect()
    }

    fn offset(&self, height: u16, count: usize) -> usize {
        self.selected
            .saturating_add(1)
            .saturating_sub(usize::from(height))
            .min(count.saturating_sub(usize::from(height)))
    }

    fn toggle_scope(&mut self) {
        self.all = !self.all;
        self.selected = 0;
    }

    fn start_custom(&mut self) {
        let mut input = field("app-custom");
        input.value = self.current.clone();
        input.cursor = input.value.len();
        self.custom = Some(input);
        self.error = None;
    }

    pub fn render(&self, frame: &mut Frame<'_>, area: Rect) {
        let (outer, rows) = layout(area);
        let title = Style::default().add_modifier(Modifier::BOLD);
        frame.render_widget(Clear, outer);
        frame.render_widget(pane().title(" Application picker "), outer);
        frame.render_widget(
            Paragraph::new(format!("▰  {}", self.role.title())).style(title),
            rows[0],
        );
        if let Some(custom) = &self.custom {
            frame.render_widget(
                Paragraph::new("Desktop ID or executable command").style(title),
                rows[1],
            );
            frame.render_widget(Paragraph::new(format!("[ {} ]", custom.value)), rows[2]);
            frame.render_widget(
                Paragraph::new(
                    self.error
                        .as_deref()
                        .unwrap_or("Enter Use value  ·  Esc Back"),
                ),
                rows[4],
            );
            return;
        }
        let tools = Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).split(rows[1]);
        frame.render_widget(
            Paragraph::new(action_label(
                "F2",
                if self.all {
                    "Show matching apps"
                } else {
                    "Show all apps"
                },
                tools[0].width,
            )),
            tools[0],
        );
        frame.render_widget(
            Paragraph::new(action_label("F3", "Enter manually", tools[1].width)),
            tools[1],
        );
        frame.render_widget(
            Paragraph::new(format!("Search › {}", self.search.value)),
            rows[2],
        );
        let items = self.visible();
        let offset = self.offset(rows[3].height, items.len());
        for (row, option) in items
            .iter()
            .skip(offset)
            .take(usize::from(rows[3].height))
            .enumerate()
        {
            let focused = row + offset == self.selected;
            let prefix = if focused { "▶" } else { " " };
            let current = if option.value == self.current {
                "  (current)"
            } else {
                ""
            };
            let line = format!("{prefix}  {}{current}  ·  {}", option.label, option.value);
            let style = if focused {
                title.add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
            frame.render_widget(
                Paragraph::new(line).style(style),
                Rect {
                    y: rows[3].y + row as u16,
                    height: 1,
                    ..rows[3]
                },
            );
        }
        if items.is_empty() {
            frame.render_widget(
                Paragraph::new("No apps found. Try F2 or enter a value with F3."),
                rows[3],
            );
        }
        frame.render_widget(
            Paragraph::new("↑/↓ Move  ·  Enter or click to choose  ·  Esc Cancel"),
            rows[4],
        );
    }

    pub fn handle(&mut self, event: &Event, state: &mut AppState) -> Outcome {
        let key = match event {
            Event::Key(key) => Some(&key.code),
            _ => None,
        };
        if let Some(custom) = &mut self.custom {
            match key {
                Some(Key::Esc) => self.custom = None,
                Some(Key::Enter) => match validate(self.index, &custom.value) {
                    Ok(()) => return Outcome::Select(custom.value.clone()),
                    Err(_) => {
                        self.error = Some("Use a valid desktop ID or executable name.".into())
                    }
                },
                _ => {
                    custom.handle_event(event, state);
                }
            }
            return Outcome::Active;
        }
        let (_, rows) = layout(state.dims);
        let count = self.visible().len();
        match event {
            Event::Key(key) => match key.code {
                Key::Esc => return Outcome::Cancel,
                Key::F(2) => self.toggle_scope(),
                Key::F(3) => self.start_custom(),
                Key::Enter => {
                    if let Some(option) = self.visible().get(self.selected) {
                        return Outcome::Select(option.value.clone());
                    }
                }
                Key::Up | Key::BackTab => self.selected = self.selected.saturating_sub(1),
                Key::Down | Key::Tab => {
                    self.selected = (self.selected + 1).min(count.saturating_sub(1))
                }
                _ => {
                    if matches!(
                        self.search.handle_event(event, state),
                        quickshelf::EventOutcome::Consumed
                    ) {
                        self.selected = 0;
                    }
                }
            },
            Event::Paste(_) => {
                self.search.handle_event(event, state);
                self.selected = 0;
            }
            Event::Mouse(Mouse::WheelUp { .. }) => self.selected = self.selected.saturating_sub(1),
            Event::Mouse(Mouse::WheelDown { .. }) => {
                self.selected = (self.selected + 1).min(count.saturating_sub(1))
            }
            Event::Mouse(Mouse::Press {
                button: MouseButton::Left,
                column,
                row,
            }) => {
                let point = Position::new(*column, *row);
                if rows[1].contains(point) {
                    if *column < rows[1].x + rows[1].width / 2 {
                        self.toggle_scope();
                    } else {
                        self.start_custom();
                    }
                } else if rows[3].contains(point) {
                    let index = self.offset(rows[3].height, count) + usize::from(*row - rows[3].y);
                    if let Some(option) = self.visible().get(index) {
                        return Outcome::Select(option.value.clone());
                    }
                }
            }
            _ => {}
        }
        Outcome::Active
    }
}
