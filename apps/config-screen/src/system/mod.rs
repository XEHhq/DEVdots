//! DEVdots desktop panels hosted by QuickShelf.
mod backend;
mod clipboard;
mod monitor;
mod slider;

pub(crate) use clipboard::{capture, cleanup};
use clipboard::{ClipRow, Operation};

use crate::notifications::Palette;
use quickshelf::{
    components::Input,
    event::{KeyEventCode as Key, MouseButton, MouseCodeEvent as Mouse},
    layout::MainContent,
    state::AppState,
    App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Layout, Margin, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};
use std::{io, path::PathBuf, thread, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Wifi,
    Bluetooth,
    Clipboard,
    ClipboardDelete,
    ClipboardPinned,
    ClipboardTrash,
    ClipboardWipe,
    Audio,
    Brightness,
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
            Self::ClipboardPinned => "Pinned clipboard items",
            Self::ClipboardTrash => "Clipboard Trash",
            Self::ClipboardDelete => "Delete clipboard entries",
            Self::ClipboardWipe => "Clear clipboard history",
            Self::Audio => "Sound",
            Self::Brightness => "Display brightness",
            Self::Power => "Session and power",
            Self::Profile => "Power profiles",
            Self::Wallpaper => "Wallpapers",
            Self::LiveWallpaper => "Live wallpapers",
            Self::Menu => "DEVdots controls",
            Self::Spotlight => "Spotlight",
        }
    }

    fn network(self) -> bool {
        matches!(self, Self::Wifi | Self::Bluetooth)
    }

    fn clipboard(self) -> bool {
        matches!(
            self,
            Self::Clipboard
                | Self::ClipboardPinned
                | Self::ClipboardTrash
                | Self::ClipboardDelete
                | Self::ClipboardWipe
        )
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Wifi => "NetworkManager  /  Available networks and saved connections",
            Self::Bluetooth => "BlueZ  /  Nearby and remembered devices",
            Self::Audio => "Input and output devices",
            Self::Brightness => "Backlight level and presets",
            Self::Profile => "Available power profiles",
            Self::Power => "Session controls and shutdown",
            Self::Wallpaper | Self::LiveWallpaper => {
                "Choose a wallpaper to update the desktop palette"
            }
            Self::Spotlight => "Search apps, files and folders",
            Self::Menu => "Apps and desktop controls",
            _ => "",
        }
    }

    fn filterable(self) -> bool {
        matches!(
            self,
            Self::Wifi
                | Self::Bluetooth
                | Self::Clipboard
                | Self::ClipboardPinned
                | Self::ClipboardTrash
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
    Clip(Operation),
    View(View),
    SearchWeb,
    Info,
    Level(slider::Level),
}

struct Row {
    label: String,
    action: Action,
    pinned: bool,
    preview: Option<PathBuf>,
    clip: Option<ClipRow>,
    shortcut: Option<Key>,
    detail: Option<String>,
}

impl Row {
    fn new(label: impl Into<String>, action: Action) -> Self {
        Self {
            label: label.into(),
            action,
            pinned: false,
            preview: None,
            clip: None,
            shortcut: None,
            detail: None,
        }
    }
    fn shortcut(mut self, key: Key) -> Self {
        self.shortcut = Some(key);
        self
    }

    fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }
}

enum Work {
    Command(backend::Invocation),
    Clip(Operation),
    Add(String),
}

impl Work {
    fn execute(self) -> Result<bool, String> {
        match self {
            Self::Command(command) => backend::execute(command).map(|_| false),
            Self::Clip(operation) => clipboard::execute(operation),
            Self::Add(text) => clipboard::add(text.as_bytes(), "text")
                .map(|()| false)
                .map_err(|error| error.to_string()),
        }
    }
}

enum Prompt {
    Confirm(String, Work),
    Password(String),
    Add,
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
    busy_since: Instant,
    entry: Input,
    palette: Palette,
    pending_view: Option<View>,
    drag: Option<(slider::Level, Rect, u16)>,
}

fn input(name: &str) -> Input {
    let mut input = Input::new(name);
    input.focused = true;
    input
}

impl Panel {
    fn load(&mut self, action: Option<Work>) {
        if self.worker.is_some() {
            return;
        }
        let view = self.view;
        self.busy_since = Instant::now();
        self.status = if action.is_some() {
            "Working…"
        } else {
            "Loading…"
        }
        .into();
        self.worker = Some(thread::spawn(move || {
            let mut close = false;
            let status = action.map(|action| match action.execute() {
                Ok(should_close) => {
                    close = should_close;
                    "Done".to_string()
                }
                Err(error) => error,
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
            .filter(|row| row.shortcut.is_none())
            .filter(|row| {
                row.pinned || filter.is_empty() || row.label.to_lowercase().contains(&filter)
            })
            .collect()
    }

    fn reset_selection_after_filter(&mut self) {
        self.selected = if self.filter.value.is_empty() {
            0
        } else {
            let rows = self.visible();
            rows.iter()
                .position(|row| !row.pinned)
                .unwrap_or(if self.view == View::Spotlight {
                    0
                } else {
                    rows.len()
                })
        };
    }

    fn switch_view(&mut self, view: View) {
        if self.worker.is_some() {
            self.pending_view = Some(view);
            return;
        }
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
            Action::Command(command) => self.load(Some(Work::Command(command))),
            Action::Confirm(command) => {
                self.prompt = Some(Prompt::Confirm(row.0, Work::Command(command)))
            }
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
            Action::Clip(operation) => match operation {
                Operation::ClearHistory | Operation::Trash(_) => {
                    self.prompt = Some(Prompt::Confirm(row.0, Work::Clip(operation)));
                }
                _ => self.load(Some(Work::Clip(operation))),
            },
            Action::Info | Action::Level(_) => {}
        }
    }

    fn submit(&mut self) {
        match self.prompt.take() {
            Some(Prompt::Add) => {
                let entry = std::mem::replace(&mut self.entry, input("clipboard-entry")).value;
                if entry.is_empty() {
                    self.status = "Enter text to add it to History".into();
                    self.prompt = Some(Prompt::Add);
                } else {
                    self.load(Some(Work::Add(entry)));
                }
            }
            Some(Prompt::Confirm(_, command)) => self.load(Some(command)),
            Some(Prompt::Password(ssid)) => {
                let password =
                    std::mem::replace(&mut self.password, input("system-password")).value;
                if password.is_empty() {
                    self.status = "Enter a Wi-Fi password to connect".into();
                    self.prompt = Some(Prompt::Password(ssid));
                } else {
                    self.load(Some(Work::Command(backend::wifi_password(&ssid, password))));
                }
            }
            None => {}
        }
    }
    fn render_network(
        &self,
        frame: &mut Frame<'_>,
        heading: Rect,
        layout: &NetworkLayout,
        count: usize,
    ) {
        let palette = &self.palette;
        let base = Style::default().bg(palette.card).fg(palette.text);
        let accent = Style::default()
            .fg(palette.accent)
            .add_modifier(Modifier::BOLD);
        let muted = Style::default().fg(palette.muted);
        frame.render_widget(Paragraph::new("  Radio controls").style(accent), heading);
        for ((key, caption), button) in NETWORK_BUTTONS
            .iter()
            .zip(segments(layout.controls, NETWORK_BUTTONS.len()).iter())
        {
            let control = self
                .rows
                .iter()
                .find(|row| row.shortcut.as_ref() == Some(key));
            let enabled = self.worker.is_none() && (*key == Key::F(5) || control.is_some());
            let label = if *key == Key::F(2) && button.width >= 23 {
                control.map_or_else(|| (*caption).to_owned(), |row| format!("F2  {}", row.label))
            } else {
                (*caption).to_owned()
            };
            frame.render_widget(
                Paragraph::new(format!("[ {label} ]")).style(if enabled { base } else { muted }),
                *button,
            );
        }
        let title = if self.view == View::Wifi {
            " Wi-Fi networks "
        } else {
            " Bluetooth devices "
        };
        frame.render_widget(
            network_frame().title(title).border_style(accent),
            layout.frame,
        );
        frame.render_widget(
            Paragraph::new(format!(
                "  Filter: {}   ·   {count} items",
                self.filter.value
            ))
            .style(base),
            layout.search,
        );
    }

    fn service_key(&mut self, key: &Key) -> bool {
        if self.prompt.is_some() || self.worker.is_some() {
            return false;
        }
        let command = self.rows.iter().find_map(|row| match &row.action {
            Action::Command(command) if row.shortcut.as_ref() == Some(key) => Some(command.clone()),
            _ => None,
        });
        if let Some(command) = command {
            self.load(Some(Work::Command(command)));
            true
        } else {
            false
        }
    }

    fn adjust_level(&mut self, key: &Key) -> bool {
        if self.worker.is_some() {
            return false;
        }
        let Some(Action::Level(level)) = self.visible().get(self.selected).map(|row| &row.action)
        else {
            return false;
        };
        let value = match key {
            Key::Left => level.value.saturating_sub(5),
            Key::Right => level.value.saturating_add(5),
            Key::Home => level.min,
            Key::End => 100,
            _ => return false,
        };
        self.load(Some(Work::Command(level.set(value))));
        true
    }

    fn clipboard_tab(&mut self, key: &Key) -> bool {
        if !self.view.clipboard() {
            return false;
        }
        let scope = self.pending_view.unwrap_or(self.view);
        let tab = CLIP_TABS
            .iter()
            .position(|(view, _)| *view == scope)
            .unwrap_or(0);
        let next = match key {
            Key::Tab | Key::F(6) => (tab + 1) % CLIP_TABS.len(),
            Key::BackTab => (tab + CLIP_TABS.len() - 1) % CLIP_TABS.len(),
            Key::Left if self.filter.value.is_empty() => tab.saturating_sub(1),
            Key::Right if self.filter.value.is_empty() => (tab + 1).min(CLIP_TABS.len() - 1),
            _ => return false,
        };
        self.switch_view(CLIP_TABS[next].0);
        true
    }

    fn clip_key(&mut self, key: Key) -> bool {
        if !self.view.clipboard() || self.prompt.is_some() || self.worker.is_some() {
            return false;
        }
        let clip = self.visible().get(self.selected).and_then(|row| row.clip);
        match key {
            Key::F(2) => self.prompt = Some(Prompt::Add),
            Key::F(3) => {
                if let Some(clip) = clip.filter(|clip| !clip.trashed) {
                    self.load(Some(Work::Clip(Operation::Pin(clip.id, !clip.pinned))));
                }
            }
            Key::Delete => {
                if let Some(clip) = clip {
                    if clip.trashed {
                        self.prompt = Some(Prompt::Confirm(
                            "permanently delete the selected clip".into(),
                            Work::Clip(Operation::Purge(clip.id)),
                        ));
                    } else {
                        self.load(Some(Work::Clip(Operation::Trash(clip.id))));
                    }
                }
            }
            Key::F(7) if self.view == View::ClipboardTrash => {
                self.prompt = Some(Prompt::Confirm(
                    "empty Clipboard Trash permanently".into(),
                    Work::Clip(Operation::EmptyTrash),
                ));
            }
            _ => return false,
        }
        true
    }
}

const PANEL_LAYOUT: MainContent = MainContent {
    margin: Margin::new(1, 1),
    padding: Margin::new(2, 1),
    border: 1,
    header_rows: 3,
    footer_rows: 3,
};

fn areas(area: Rect) -> [Rect; 6] {
    let content = PANEL_LAYOUT.split(area);
    let header = Layout::vertical([Constraint::Length(1); 3]).split(content.header);
    let footer =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).split(content.footer);
    [
        header[0],
        header[2],
        content.main_content,
        footer[0],
        footer[1],
        header[1],
    ]
}

const CLIP_TABS: [(View, &str); 3] = [
    (View::Clipboard, "History"),
    (View::ClipboardPinned, "Pinned"),
    (View::ClipboardTrash, "Trash"),
];

fn segments(area: Rect, count: usize) -> std::rc::Rc<[Rect]> {
    Layout::horizontal(vec![Constraint::Fill(1); count]).split(area)
}

const NETWORK_BUTTONS: [(Key, &str); 3] = [
    (Key::F(2), "F2  Radio"),
    (Key::F(4), "F4  Scan"),
    (Key::F(5), "F5  Refresh"),
];

struct NetworkLayout {
    controls: Rect,
    frame: Rect,
    search: Rect,
    list: Rect,
    details: Rect,
}

fn network_frame() -> Block<'static> {
    Block::default().borders(Borders::TOP)
}

fn network_layout(view: View, area: Rect) -> NetworkLayout {
    let sections = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(if area.height >= 6 { 1 } else { 0 }),
        Constraint::Min(0),
    ])
    .split(area);
    let (frame, details) = content(view, sections[2]);
    let inner = network_frame().inner(frame);
    let search = Rect {
        height: inner.height.min(1),
        ..inner
    };
    let list = Rect {
        y: search.bottom(),
        height: inner.height.saturating_sub(search.height),
        ..inner
    };
    NetworkLayout {
        controls: sections[0],
        frame,
        search,
        list,
        details,
    }
}

fn list_area(view: View, area: Rect) -> Rect {
    if view.network() {
        network_layout(view, area).list
    } else {
        content(view, area).0
    }
}

fn content(view: View, area: Rect) -> (Rect, Rect) {
    if view.network() && area.width >= 68 {
        let split = Layout::horizontal([Constraint::Min(44), Constraint::Length(28)]).split(area);
        (split[0], split[1].inner(Margin::new(1, 0)))
    } else if matches!(view, View::Wallpaper | View::LiveWallpaper)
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

const POWER_CARDS: [(&str, &str); 5] = [
    ("●", "Lock and keep apps open"),
    ("↪", "End this desktop session"),
    ("☾", "Sleep and resume"),
    ("↻", "Restart this computer"),
    ("⏻", "Turn this computer off"),
];

fn power_cards(area: Rect) -> Vec<Rect> {
    let columns = power_columns(area);
    let height = if columns == 1 {
        if area.height >= 10 {
            2
        } else {
            1
        }
    } else {
        4
    };
    (0..POWER_CARDS.len())
        .map(|index| {
            let x = (index % columns) as u16 * (area.width / columns as u16);
            let y = (index / columns) as u16 * height;
            Rect::new(
                area.x + x,
                area.y + y,
                (area.width / columns as u16).saturating_sub(1),
                if height == 1 { 1 } else { height - 1 },
            )
            .intersection(area)
        })
        .collect()
}

fn power_columns(area: Rect) -> usize {
    if area.width >= 70 && area.height >= 8 {
        3
    } else {
        1
    }
}

fn toolbar(view: View, prompt: bool, back: bool) -> Vec<(Key, &'static str)> {
    if prompt {
        return vec![(Key::Enter, "Enter  Confirm"), (Key::Esc, "Esc  Cancel")];
    }
    if view.clipboard() {
        return if view == View::ClipboardTrash {
            vec![
                (Key::Enter, "Enter  Restore"),
                (Key::Delete, "Del  Purge"),
                (Key::F(7), "F7  Empty Trash"),
                (Key::Esc, "Esc  Close"),
            ]
        } else {
            vec![
                (Key::F(2), "F2  Add"),
                (Key::F(3), "F3  Pin / Unpin"),
                (Key::Delete, "Del  Trash"),
                (Key::Esc, "Esc  Close"),
            ]
        };
    }
    vec![
        (Key::F(5), "F5  Refresh"),
        (Key::Esc, if back { "Esc  Back" } else { "Esc  Close" }),
    ]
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
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(palette.muted)),
            PANEL_LAYOUT.split(area).frame,
        );
        if self.view.clipboard() {
            let tabs = segments(areas[5], CLIP_TABS.len());
            for ((view, label), tab) in CLIP_TABS.into_iter().zip(tabs.iter()) {
                let current = self.pending_view.unwrap_or(self.view);
                let active = current == view
                    || (view == View::Clipboard
                        && matches!(current, View::ClipboardDelete | View::ClipboardWipe));
                frame.render_widget(
                    Paragraph::new(if active {
                        format!("  ●  [ {label} ]")
                    } else {
                        format!("     [ {label} ]")
                    })
                    .style(if active { selected } else { base }),
                    *tab,
                );
            }
        } else {
            frame.render_widget(
                Paragraph::new(self.view.subtitle()).style(Style::default().fg(palette.muted)),
                areas[5],
            );
        }
        frame.render_widget(
            Paragraph::new(format!("  ▰  {}  ━━━━━━━━━", self.view.title())).style(
                Style::default()
                    .fg(palette.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            areas[0],
        );
        if let Some(prompt) = &self.prompt {
            let message = match prompt {
                Prompt::Confirm(label, _) => format!("  Confirm {label}?"),
                Prompt::Add => format!("  Add text  ›  {}", self.entry.value),
                Prompt::Password(ssid) => format!(
                    "  Password for {ssid}  {}",
                    "•".repeat(self.password.value.chars().count())
                ),
            };
            frame.render_widget(Paragraph::new(message).style(selected), areas[1]);
            let (title, explanation, color) = match prompt {
                Prompt::Confirm(_, _) => (
                    " Confirm action ",
                    if self.view == View::Power {
                        "Save your work before continuing. Enter confirms and Esc goes back."
                    } else {
                        "Enter confirms the selected action. Esc returns to the list."
                    },
                    palette.warning,
                ),
                Prompt::Add => (
                    " New clipboard entry ",
                    "Type or paste text, then press Enter to add it to History.",
                    palette.accent,
                ),
                Prompt::Password(_) => (
                    " Wi-Fi credentials ",
                    "Enter the network password. Your input is hidden.",
                    palette.accent,
                ),
            };
            let dialog = Rect {
                height: areas[2].height.min(5),
                ..areas[2]
            };
            frame.render_widget(
                Paragraph::new(explanation)
                    .wrap(ratatui::widgets::Wrap { trim: true })
                    .style(base)
                    .block(
                        Block::default()
                            .title(title)
                            .borders(Borders::ALL)
                            .border_style(Style::default().fg(color)),
                    ),
                dialog,
            );
        } else {
            let rows = self.visible();
            let caption = if self.view == View::Power {
                "Choose a session or power action".into()
            } else if matches!(self.view, View::Audio | View::Brightness) {
                "Drag the handle or use ←/→ to adjust the selected slider".into()
            } else if self.view.filterable() {
                format!("  Filter: {}   ·   {} items", self.filter.value, rows.len())
            } else {
                format!("  {} items", rows.len())
            };
            let (list, preview) = if self.view.network() {
                let layout = network_layout(self.view, areas[2]);
                self.render_network(frame, areas[1], &layout, rows.len());
                (layout.list, layout.details)
            } else {
                frame.render_widget(Paragraph::new(caption).style(base), areas[1]);
                content(self.view, areas[2])
            };
            if self.view.network() && !preview.is_empty() {
                let detail = rows
                    .get(self.selected)
                    .and_then(|row| row.detail.as_deref())
                    .unwrap_or("Select a network or device to see its connection details.");
                frame.render_widget(
                    Paragraph::new(detail)
                        .wrap(ratatui::widgets::Wrap { trim: true })
                        .style(base)
                        .block(
                            Block::default()
                                .title(" Connection ")
                                .borders(Borders::ALL)
                                .border_style(Style::default().fg(palette.accent)),
                        ),
                    preview,
                );
            } else if !preview.is_empty()
                && rows.get(self.selected).and_then(|row| row.preview.as_ref())
                    == self.preview.path.as_ref()
            {
                self.preview.render(frame, preview);
            }
            if self.view == View::Power {
                for (index, ((row, (icon, detail)), card)) in rows
                    .iter()
                    .zip(POWER_CARDS)
                    .zip(power_cards(list))
                    .enumerate()
                {
                    let style = if index == self.selected {
                        selected
                    } else {
                        base
                    };
                    let lines = vec![
                        Line::from(vec![
                            Span::styled(
                                format!("  {icon}  "),
                                Style::default().fg(if index == self.selected {
                                    palette.selected_text
                                } else if index >= 3 {
                                    palette.warning
                                } else {
                                    palette.accent
                                }),
                            ),
                            Span::styled(row.label.as_str(), style.add_modifier(Modifier::BOLD)),
                        ]),
                        Line::styled(format!("     {detail}"), style),
                    ];
                    frame.render_widget(Paragraph::new(lines).style(style), card);
                }
            }
            let start = self.offset(list.height, rows.len());
            for (y, row) in rows
                .iter()
                .skip(start)
                .take(if self.view == View::Power {
                    0
                } else {
                    usize::from(list.height)
                })
                .enumerate()
            {
                let focused = start + y == self.selected;
                let line = Rect {
                    y: list.y + y as u16,
                    height: 1,
                    ..list
                };
                let passive = matches!(row.action, Action::Info);
                let style = if focused && !passive {
                    selected
                } else if row.pinned {
                    base.fg(palette.accent).add_modifier(Modifier::BOLD)
                } else if passive {
                    Style::default().fg(palette.muted)
                } else if y % 2 == 0 {
                    base
                } else {
                    Style::default().fg(palette.text)
                };
                let marker = match (focused, &row.action) {
                    (true, Action::Info) => " › · ",
                    (false, Action::Info) => "   · ",
                    (true, _) => " ▶   ",
                    (false, _) => "   › ",
                };
                frame.render_widget(Block::default().style(style), line);
                let track = slider::track(line);
                let label = if matches!(row.action, Action::Level(_)) && !track.is_empty() {
                    Rect {
                        width: track.x - line.x,
                        ..line
                    }
                } else {
                    line
                };
                frame.render_widget(
                    Paragraph::new(format!("{marker}{}", row.label)).style(style),
                    label,
                );
                if let Action::Level(level) = row.action {
                    let value = self
                        .drag
                        .filter(|(_, rect, _)| rect.y == track.y)
                        .map_or(level.value, |(_, _, value)| value);
                    slider::draw(frame, track, value, palette);
                }
            }
            if rows.is_empty() && self.worker.is_none() {
                let message = match self.view {
                    View::ClipboardPinned => "No pinned items. Pin a clip from History with F3.",
                    View::ClipboardTrash => "Trash is empty.",
                    View::Clipboard | View::ClipboardDelete => {
                        "No clipboard entries match. Copy something or press F2 to add text."
                    }
                    View::Wifi | View::Bluetooth if !self.filter.value.is_empty() => {
                        "No matches. Clear the filter to show all items."
                    }
                    View::Wifi => "No networks to show. Turn on Wi-Fi or try Scan.",
                    View::Bluetooth => "No devices to show. Turn on Bluetooth or try Scan.",
                    _ => "No items to show",
                };
                frame.render_widget(Paragraph::new(message).style(base), list);
            }
        }
        let status = if self.worker.is_some() {
            let spinner = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
            let tick = (self.busy_since.elapsed().as_millis() / 80) as usize % spinner.len();
            format!("{}  {}", spinner[tick], self.status)
        } else if self.status.is_empty() {
            if self.view.clipboard() {
                "↑/↓ Select  ·  Enter Copy or Restore  ·  Tab / Shift+Tab Switch tabs  ·  F5 Refresh"
            } else if self.view == View::Power {
                "Arrow keys Select  ·  Enter or click to choose"
            } else {
                "↑/↓ Select  ·  Enter Activate  ·  Click a row to activate"
            }
            .into()
        } else {
            self.status.clone()
        };
        frame.render_widget(
            Paragraph::new(status)
                .style(Style::default().fg(palette.muted))
                .wrap(ratatui::widgets::Wrap { trim: true }),
            areas[3],
        );
        let actions = toolbar(self.view, self.prompt.is_some(), self.return_to_menu);
        for ((_, caption), button) in actions.iter().zip(segments(areas[4], actions.len()).iter()) {
            frame.render_widget(
                Paragraph::new(format!("[ {caption} ]")).style(base),
                *button,
            );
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
            if let Some(view) = self.pending_view.take() {
                self.switch_view(view);
                return;
            }
            self.status = response.1.unwrap_or_default();
            let selected_clip = self
                .visible()
                .get(self.selected)
                .and_then(|row| row.clip)
                .map(|clip| clip.id);
            match response.0 {
                Ok(rows) => self.rows = rows,
                Err(error) if self.status.is_empty() => self.status = error,
                Err(_) => {}
            }
            let visible = self.visible();
            self.selected = selected_clip
                .and_then(|id| {
                    visible
                        .iter()
                        .position(|row| row.clip.is_some_and(|clip| clip.id == id))
                })
                .unwrap_or_else(|| self.selected.min(visible.len().saturating_sub(1)));
        }
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        if let Some((level, track, value)) = &mut self.drag {
            match event {
                Event::Mouse(Mouse::Hold { column, .. }) => {
                    *value = slider::value_at(*track, *column, level.min);
                    return EventOutcome::Consumed;
                }
                Event::Mouse(Mouse::Release {
                    button: MouseButton::Left,
                    column,
                    ..
                }) => {
                    let command = level.set(slider::value_at(*track, *column, level.min));
                    self.drag = None;
                    self.load(Some(Work::Command(command)));
                    return EventOutcome::Consumed;
                }
                Event::Resize(..) | Event::Key(_) => self.drag = None,
                _ => {}
            }
        }
        if let Event::Mouse(Mouse::Press {
            button: MouseButton::Left,
            row,
            column,
        }) = event
        {
            let areas = areas(state.dims);
            let point = Position::new(*column, *row);
            let actions = toolbar(self.view, self.prompt.is_some(), self.return_to_menu);
            for ((key, _), button) in actions.iter().zip(segments(areas[4], actions.len()).iter()) {
                if button.contains(point) {
                    return self.handle_event(
                        &Event::Key(quickshelf::event::KeyCodeEvent {
                            code: key.clone(),
                            modifiers: Default::default(),
                        }),
                        state,
                    );
                }
            }
            if self.view.clipboard() && self.prompt.is_none() {
                for ((view, _), tab) in CLIP_TABS
                    .into_iter()
                    .zip(segments(areas[5], CLIP_TABS.len()).iter())
                {
                    if tab.contains(point) && view != self.view {
                        self.switch_view(view);
                        return EventOutcome::Consumed;
                    }
                }
            }
            if self.view.network() && self.prompt.is_none() {
                let controls = network_layout(self.view, areas[2]).controls;
                for ((key, _), button) in NETWORK_BUTTONS
                    .iter()
                    .zip(segments(controls, NETWORK_BUTTONS.len()).iter())
                {
                    if button.contains(point) {
                        if *key == Key::F(5) {
                            self.load(None);
                        } else {
                            self.service_key(key);
                        }
                        return EventOutcome::Consumed;
                    }
                }
            }
            let list = list_area(self.view, areas[2]);
            if self.prompt.is_none() && list.contains(point) {
                if self.view == View::Power {
                    if let Some(index) = power_cards(list)
                        .iter()
                        .position(|card| card.contains(point))
                    {
                        self.selected = index;
                        self.activate(state);
                    }
                    return EventOutcome::Consumed;
                }
                let len = self.visible().len();
                let index = self.offset(list.height, len) + usize::from(*row - list.y);
                if index < len {
                    self.selected = index;
                    let track = slider::track(Rect {
                        y: *row,
                        height: 1,
                        ..list
                    });
                    if let Some(Action::Level(level)) =
                        self.visible().get(index).map(|row| &row.action)
                    {
                        if track.contains(point) && self.worker.is_none() {
                            self.drag =
                                Some((*level, track, slider::value_at(track, *column, level.min)));
                        }
                    } else {
                        self.activate(state);
                    }
                }
                return EventOutcome::Consumed;
            }
        }
        if let Event::Key(key) = event {
            if key.code == Key::Esc {
                if self.prompt.take().is_some() {
                    self.password = input("system-password");
                    self.entry = input("clipboard-entry");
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
            } else {
                match prompt {
                    Prompt::Password(_) => {
                        self.password.handle_event(event, state);
                    }
                    Prompt::Add => {
                        self.entry.handle_event(event, state);
                    }
                    Prompt::Confirm(_, _) => {}
                }
            }
            return EventOutcome::Consumed;
        }
        let last = self.visible().len().saturating_sub(1);
        let page = usize::from(list_area(self.view, areas(state.dims)[2]).height.max(1));
        match event {
            Event::Key(key) => match key.code {
                _ if self.clipboard_tab(&key.code)
                    || self.clip_key(key.code.clone())
                    || self.service_key(&key.code)
                    || self.adjust_level(&key.code) => {}
                Key::Left if self.view == View::Power => {
                    self.selected = self.selected.saturating_sub(1)
                }
                Key::Right if self.view == View::Power => {
                    self.selected = (self.selected + 1).min(last)
                }
                Key::Up if self.view == View::Power => {
                    self.selected = self
                        .selected
                        .saturating_sub(power_columns(areas(state.dims)[2]))
                }
                Key::Down if self.view == View::Power => {
                    self.selected = (self.selected + power_columns(areas(state.dims)[2])).min(last)
                }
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
        "clipboard-pinned" => View::ClipboardPinned,
        "clipboard-trash" => View::ClipboardTrash,
        "clipboard-wipe" => View::ClipboardWipe,
        "audio" => View::Audio,
        "brightness" => View::Brightness,
        "monitor" => return monitor::run(),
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
        busy_since: Instant::now(),
        entry: input("clipboard-entry"),
        palette: Palette::load(),
        drag: None,
        pending_view: None,
    };
    panel.load(None);
    app.add_component(Box::new(panel));
    app.run()
}
