//! DEVdots desktop panels hosted by QuickShelf.
mod backend;

use crate::notifications::Palette;
use quickshelf::{
    components::Input,
    event::{KeyEventCode as Key, MouseButton, MouseCodeEvent as Mouse},
    state::AppState,
    App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Layout, Margin, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};
use std::{
    io,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Wifi,
    Bluetooth,
    Clipboard,
    ClipboardDelete,
    ClipboardWipe,
    Audio,
    Brightness,
    Monitor,
    Power,
    Profile,
    Wallpaper,
    LiveWallpaper,
    Menu,
    Spotlight,
}

impl View {
    fn title(self) -> &'static str {
        match self {
            Self::Wifi => "Wi-Fi",
            Self::Bluetooth => "Bluetooth",
            Self::Clipboard => "Clipboard history",
            Self::ClipboardDelete => "Delete clipboard entries",
            Self::ClipboardWipe => "Clear clipboard history",
            Self::Audio => "Sound",
            Self::Brightness => "Display brightness",
            Self::Monitor => "System monitor",
            Self::Power => "Session and power",
            Self::Profile => "Power profiles",
            Self::Wallpaper => "Wallpapers",
            Self::LiveWallpaper => "Live wallpapers",
            Self::Menu => "DEVdots controls",
            Self::Spotlight => "Spotlight",
        }
    }

    fn filterable(self) -> bool {
        matches!(
            self,
            Self::Wifi
                | Self::Bluetooth
                | Self::Clipboard
                | Self::ClipboardDelete
                | Self::Wallpaper
                | Self::LiveWallpaper
                | Self::Spotlight
        )
    }
}

#[derive(Clone)]
enum Action {
    Command(backend::Invocation),
    Confirm(backend::Invocation),
    Open(backend::Invocation),
    WifiPassword(String),
    View(View),
    SearchWeb,
    Info,
}

struct Row {
    label: String,
    action: Action,
    pinned: bool,
    preview: Option<PathBuf>,
}

impl Row {
    fn new(label: impl Into<String>, action: Action) -> Self {
        Self {
            label: label.into(),
            action,
            pinned: false,
            preview: None,
        }
    }
    fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }
}

enum Prompt {
    Confirm(String, backend::Invocation),
    Password(String),
}

type PanelResult = Result<Vec<Row>, String>;
type WorkerResult = (PanelResult, Option<String>, bool);
type Thumbnail = Vec<Vec<(char, Color, Color)>>;

const PREVIEW_WIDTH: u16 = 30;
const PREVIEW_HEIGHT: u16 = 12;

#[derive(Default)]
struct Preview {
    path: Option<PathBuf>,
    worker: Option<thread::JoinHandle<Thumbnail>>,
    pixels: Thumbnail,
}

impl Preview {
    fn update(&mut self, target: Option<PathBuf>) {
        if let Some(worker) = &self.worker {
            if !worker.is_finished() {
                return;
            }
            self.pixels = self.worker.take().unwrap().join().unwrap_or_default();
        }
        if target != self.path {
            self.pixels.clear();
            self.path = target;
            if let Some(path) = self.path.clone() {
                self.worker = Some(thread::spawn(move || {
                    backend::thumbnail(&path, PREVIEW_WIDTH, PREVIEW_HEIGHT)
                }));
            }
        }
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect) {
        let lines: Vec<_> = self
            .pixels
            .iter()
            .map(|line| {
                Line::from(
                    line.iter()
                        .map(|&(_, fg, bg)| Span::styled("▀", Style::default().fg(fg).bg(bg)))
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), area);
    }
}

struct Panel {
    view: View,
    return_to_menu: bool,
    preview: Preview,
    rows: Vec<Row>,
    selected: usize,
    filter: Input,
    password: Input,
    prompt: Option<Prompt>,
    worker: Option<thread::JoinHandle<WorkerResult>>,
    status: String,
    palette: Palette,
    next_refresh: Instant,
}

fn input(name: &str) -> Input {
    let mut input = Input::new(name);
    input.focused = true;
    input
}

impl Panel {
    fn load(&mut self, action: Option<backend::Invocation>) {
        if self.worker.is_some() {
            return;
        }
        let view = self.view;
        self.status = if action.is_some() {
            "Working…"
        } else {
            "Loading…"
        }
        .into();
        self.worker = Some(thread::spawn(move || {
            let mut close = false;
            let status = action.map(|invocation| {
                let copy = invocation.is_copy();
                match backend::execute(invocation) {
                    Ok(_) => {
                        close = copy;
                        "Done".to_string()
                    }
                    Err(error) => error,
                }
            });
            let rows = if close {
                Ok(Vec::new())
            } else {
                backend::rows(view)
            };
            (rows, status, close)
        }));
    }

    fn visible(&self) -> Vec<&Row> {
        let filter = self.filter.value.to_lowercase();
        self.rows
            .iter()
            .filter(|row| {
                row.pinned || filter.is_empty() || row.label.to_lowercase().contains(&filter)
            })
            .collect()
    }

    fn reset_selection_after_filter(&mut self) {
        self.selected = if self.filter.value.is_empty() {
            0
        } else {
            self.visible()
                .iter()
                .position(|row| !row.pinned)
                .unwrap_or(0)
        };
    }

    fn switch_view(&mut self, view: View) {
        self.view = view;
        self.rows.clear();
        self.selected = 0;
        self.filter = input("system-filter");
        self.load(None);
    }

    fn offset(&self, height: u16, len: usize) -> usize {
        self.selected
            .saturating_add(1)
            .saturating_sub(usize::from(height))
            .min(len.saturating_sub(usize::from(height)))
    }

    fn activate(&mut self, state: &mut AppState) {
        if self.worker.is_some() || self.prompt.is_some() {
            return;
        }
        let Some(row) = self
            .visible()
            .get(self.selected)
            .map(|row| (row.label.clone(), row.action.clone()))
        else {
            return;
        };
        match row.1 {
            Action::Command(command) => self.load(Some(command)),
            Action::Confirm(command) => self.prompt = Some(Prompt::Confirm(row.0, command)),
            Action::Open(command) => match backend::open(command) {
                Ok(()) => state.running = false,
                Err(error) => self.status = error,
            },
            Action::WifiPassword(ssid) => {
                self.password = input("system-password");
                self.prompt = Some(Prompt::Password(ssid));
            }
            Action::View(view) => {
                self.return_to_menu |= self.view == View::Menu;
                self.switch_view(view);
            }
            Action::SearchWeb => match backend::search_web(&self.filter.value) {
                Ok(()) => state.running = false,
                Err(error) => self.status = error,
            },
            Action::Info => {}
        }
    }

    fn submit(&mut self) {
        match self.prompt.take() {
            Some(Prompt::Confirm(_, command)) => self.load(Some(command)),
            Some(Prompt::Password(ssid)) => {
                let password =
                    std::mem::replace(&mut self.password, input("system-password")).value;
                if password.is_empty() {
                    self.status = "Enter a Wi-Fi password to connect".into();
                    self.prompt = Some(Prompt::Password(ssid));
                } else {
                    self.load(Some(backend::wifi_password(&ssid, password)));
                }
            }
            None => {}
        }
    }
}

fn areas(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .split(area.inner(Margin::new(1, 0)))
}

fn content(view: View, area: Rect) -> (Rect, Rect) {
    if matches!(view, View::Wallpaper | View::LiveWallpaper)
        && area.width >= 64
        && area.height > PREVIEW_HEIGHT
    {
        let split = Layout::horizontal([Constraint::Min(1), Constraint::Length(PREVIEW_WIDTH + 2)])
            .split(area);
        (split[0], split[1].inner(Margin::new(1, 0)))
    } else {
        (area, Rect::ZERO)
    }
}

fn buttons(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).split(area)
}

impl Component for Panel {
    fn id(&self) -> ComponentId {
        ComponentId::new("devdots-system")
    }
    fn wants_focus(&self) -> bool {
        true
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, _: &AppState) {
        let palette = &self.palette;
        let base = Style::default().bg(palette.card).fg(palette.text);
        let selected = Style::default()
            .bg(palette.selected)
            .fg(palette.selected_text)
            .add_modifier(Modifier::BOLD);
        let areas = areas(area);
        frame.render_widget(
            Block::default().style(Style::default().bg(palette.surface)),
            area,
        );
        frame.render_widget(
            Paragraph::new(format!("  {}", self.view.title()))
                .style(base.fg(palette.accent).add_modifier(Modifier::BOLD)),
            areas[0],
        );
        if let Some(prompt) = &self.prompt {
            let message = match prompt {
                Prompt::Confirm(label, _) => format!("  Confirm {label}?"),
                Prompt::Password(ssid) => format!(
                    "  Password for {ssid}  {}",
                    "•".repeat(self.password.value.chars().count())
                ),
            };
            frame.render_widget(Paragraph::new(message).style(selected), areas[1]);
        } else {
            let rows = self.visible();
            let caption = if self.view.filterable() {
                format!("  Filter: {}   ·   {} items", self.filter.value, rows.len())
            } else {
                format!("  {} items", rows.len())
            };
            frame.render_widget(Paragraph::new(caption).style(base), areas[1]);
            let (list, preview) = content(self.view, areas[2]);
            if !preview.is_empty()
                && rows.get(self.selected).and_then(|row| row.preview.as_ref())
                    == self.preview.path.as_ref()
            {
                self.preview.render(frame, preview);
            }
            let start = self.offset(list.height, rows.len());
            for (y, row) in rows
                .iter()
                .skip(start)
                .take(usize::from(list.height))
                .enumerate()
            {
                let focused = start + y == self.selected;
                let line = Rect {
                    y: list.y + y as u16,
                    height: 1,
                    ..list
                };
                frame.render_widget(
                    Paragraph::new(format!(
                        "{}{}",
                        if focused { " › " } else { "   " },
                        row.label
                    ))
                    .style(if focused { selected } else { base }),
                    line,
                );
            }
            if rows.is_empty() && self.worker.is_none() {
                frame.render_widget(Paragraph::new("  No items to show").style(base), areas[2]);
            }
        }
        frame.render_widget(
            Paragraph::new(self.status.as_str())
                .style(Style::default().fg(palette.muted))
                .wrap(ratatui::widgets::Wrap { trim: true }),
            areas[3],
        );
        let captions = if self.prompt.is_some() {
            [" [Enter] Confirm", " [Esc] Cancel"]
        } else {
            [
                " [F5] Refresh",
                if self.return_to_menu {
                    " [Esc] Back  ·  ↑/↓ and Enter"
                } else {
                    " [Esc] Close  ·  ↑/↓ and Enter"
                },
            ]
        };
        for (button, caption) in buttons(areas[4]).iter().zip(captions) {
            frame.render_widget(Paragraph::new(caption).style(base), *button);
        }
    }

    fn after_render(&mut self, area: Rect, state: &mut AppState) {
        let (_, preview) = content(self.view, areas(area)[2]);
        let path = if preview.is_empty() {
            None
        } else {
            self.visible()
                .get(self.selected)
                .and_then(|row| row.preview.clone())
        };
        self.preview.update(path);
        if let Some(worker) = &self.worker {
            if !worker.is_finished() {
                return;
            }
            let response = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| (Err("Backend worker stopped".into()), None, false));
            if response.2 {
                state.running = false;
                return;
            }
            self.status = response.1.unwrap_or_default();
            match response.0 {
                Ok(rows) => self.rows = rows,
                Err(error) if self.status.is_empty() => self.status = error,
                Err(_) => {}
            }
            self.selected = self.selected.min(self.visible().len().saturating_sub(1));
            self.next_refresh = Instant::now() + Duration::from_secs(2);
        } else if self.view == View::Monitor && Instant::now() >= self.next_refresh {
            self.load(None);
        }
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        if let Event::Mouse(Mouse::Press {
            button: MouseButton::Left,
            row,
            column,
        }) = event
        {
            let areas = areas(state.dims);
            let point = Position::new(*column, *row);
            let buttons = buttons(areas[4]);
            if buttons[1].contains(point) {
                return self.handle_event(
                    &Event::Key(quickshelf::event::KeyCodeEvent {
                        code: Key::Esc,
                        modifiers: Default::default(),
                    }),
                    state,
                );
            }
            if buttons[0].contains(point) {
                if self.prompt.is_some() {
                    self.submit();
                } else {
                    self.load(None);
                }
                return EventOutcome::Consumed;
            }
            let (list, _) = content(self.view, areas[2]);
            if self.prompt.is_none() && list.contains(point) {
                let len = self.visible().len();
                let index = self.offset(list.height, len) + usize::from(*row - list.y);
                if index < len {
                    self.selected = index;
                    self.activate(state);
                }
                return EventOutcome::Consumed;
            }
        }
        if let Event::Key(key) = event {
            if key.code == Key::Esc {
                if self.prompt.take().is_some() {
                    self.password = input("system-password");
                } else if self.return_to_menu && self.worker.is_none() {
                    self.return_to_menu = false;
                    self.switch_view(View::Menu);
                } else if !self.return_to_menu {
                    state.running = false;
                }
                return EventOutcome::Consumed;
            }
        }
        if let Some(prompt) = &self.prompt {
            if matches!(event, Event::Key(key) if key.code == Key::Enter) {
                self.submit();
            } else if matches!(prompt, Prompt::Password(_)) {
                self.password.handle_event(event, state);
            }
            return EventOutcome::Consumed;
        }
        let last = self.visible().len().saturating_sub(1);
        let page = usize::from(areas(state.dims)[2].height.max(1));
        match event {
            Event::Key(key) => match key.code {
                Key::Enter => self.activate(state),
                Key::F(5) => self.load(None),
                Key::Up | Key::BackTab => self.selected = self.selected.saturating_sub(1),
                Key::Down | Key::Tab => self.selected = (self.selected + 1).min(last),
                Key::PageUp => self.selected = self.selected.saturating_sub(page),
                Key::PageDown => self.selected = (self.selected + page).min(last),
                _ if self.view.filterable() => {
                    let previous = self.filter.value.clone();
                    self.filter.handle_event(event, state);
                    if self.filter.value != previous {
                        self.reset_selection_after_filter();
                    }
                }
                _ => return EventOutcome::Ignored,
            },
            Event::Paste(_) if self.view.filterable() => {
                self.filter.handle_event(event, state);
                self.reset_selection_after_filter();
            }
            Event::Mouse(Mouse::WheelUp { .. }) => self.selected = self.selected.saturating_sub(1),
            Event::Mouse(Mouse::WheelDown { .. }) => self.selected = (self.selected + 1).min(last),
            _ => return EventOutcome::Ignored,
        }
        EventOutcome::Consumed
    }
}

pub fn run(view: &str) -> io::Result<()> {
    let view = match view {
        "wifi" => View::Wifi,
        "bluetooth" => View::Bluetooth,
        "clipboard" => View::Clipboard,
        "clipboard-delete" => View::ClipboardDelete,
        "clipboard-wipe" => View::ClipboardWipe,
        "audio" => View::Audio,
        "brightness" => View::Brightness,
        "monitor" => View::Monitor,
        "power" => View::Power,
        "power-profile" => View::Profile,
        "wallpaper" => View::Wallpaper,
        "wallpaper-live" => View::LiveWallpaper,
        "menu" => View::Menu,
        "spotlight" => View::Spotlight,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unknown system panel. See devdots --help.",
            ))
        }
    };
    let mut app = App::new()?;
    let mut panel = Panel {
        view,
        return_to_menu: false,
        preview: Preview::default(),
        rows: Vec::new(),
        selected: 0,
        filter: input("system-filter"),
        password: input("system-password"),
        prompt: None,
        worker: None,
        status: String::new(),
        palette: Palette::load(),
        next_refresh: Instant::now(),
    };
    panel.load(None);
    app.add_component(Box::new(panel));
    app.run()
}
