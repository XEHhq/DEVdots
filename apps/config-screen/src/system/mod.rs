//! DEVdots desktop panels hosted by QuickShelf.
mod backend;
mod clipboard;
mod monitor;
mod network;
mod slider;

pub(crate) use clipboard::{capture, cleanup};
use clipboard::{ClipRow, Operation};
use devdots_desktop_panes::action_label;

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
    device: Option<network::Device>,
    control: bool,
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
            device: None,
            control: false,
        }
    }
    fn shortcut(mut self, key: Key) -> Self {
        self.shortcut = Some(key);
        self
    }

    fn control(mut self) -> Self {
        self.control = true;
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

#[derive(Clone, PartialEq, Eq)]
enum PreviewSource {
    Wallpaper(PathBuf),
    Clip(i64),
}

#[derive(Clone, PartialEq, Eq)]
struct PreviewTarget {
    source: PreviewSource,
    width: u16,
    height: u16,
}

#[derive(Default)]
struct Preview {
    target: Option<PreviewTarget>,
    worker: Option<thread::JoinHandle<Thumbnail>>,
    pixels: Thumbnail,
}

impl Preview {
    fn update(&mut self, target: Option<PreviewTarget>) {
        if let Some(worker) = &self.worker {
            if !worker.is_finished() {
                return;
            }
            self.pixels = self.worker.take().unwrap().join().unwrap_or_default();
        }
        if target != self.target {
            self.pixels.clear();
            self.worker = target.clone().map(|target| {
                thread::spawn(move || {
                    backend::thumbnail(&target.source, target.width, target.height)
                })
            });
            self.target = target;
        }
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, target: &PreviewTarget) {
        if self.target.as_ref() != Some(target) || self.pixels.is_empty() {
            if matches!(target.source, PreviewSource::Clip(_)) {
                let loading = self.target.as_ref() != Some(target) || self.worker.is_some();
                let status = if loading {
                    Line::styled(
                        "Loading image preview…",
                        Style::default().add_modifier(Modifier::DIM),
                    )
                } else {
                    Line::from("Image preview unavailable")
                };
                frame.render_widget(
                    Paragraph::new(status).wrap(ratatui::widgets::Wrap { trim: true }),
                    area,
                );
            }
            return;
        }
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

fn clip_preview_area(area: Rect) -> Rect {
    let header = area.height.min(2);
    Rect {
        y: area.y + header,
        height: area.height - header,
        ..area
    }
}

fn preview_target(view: View, row: &Row, area: Rect) -> Option<PreviewTarget> {
    if area.is_empty() {
        return None;
    }
    let source = if view == View::Clipboard {
        PreviewSource::Clip(row.clip.filter(|clip| clip.image)?.id)
    } else {
        PreviewSource::Wallpaper(row.preview.clone()?)
    };
    Some(PreviewTarget {
        source,
        width: area.width.min(PREVIEW_WIDTH),
        height: area.height.min(PREVIEW_HEIGHT),
    })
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
    device_details: network::Details,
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
        self.device_details.clear();
        self.rows.clear();
        self.selected = 0;
        self.filter = input("system-filter");
        self.load(None);
    }

    fn item_rows(&self, area: Rect) -> Vec<(usize, Rect)> {
        let rows = self.visible();
        let mut positions = Vec::new();
        for (pane, controls, _) in item_panes(self.view, area) {
            let inner = group_box().inner(pane);
            let indices: Vec<_> = rows
                .iter()
                .enumerate()
                .filter_map(|(index, row)| (row.control == controls).then_some(index))
                .collect();
            let height = usize::from(inner.height);
            let offset = indices
                .iter()
                .position(|index| *index == self.selected)
                .map_or(0, |position| {
                    position
                        .saturating_add(1)
                        .saturating_sub(height)
                        .min(indices.len().saturating_sub(height))
                });
            positions.extend(
                indices
                    .into_iter()
                    .skip(offset)
                    .take(height)
                    .enumerate()
                    .map(|(y, index)| {
                        (
                            index,
                            Rect {
                                y: inner.y + y as u16,
                                height: 1,
                                ..inner
                            },
                        )
                    }),
            );
        }
        positions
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
        self.run_action(row.0, row.1, state);
    }

    fn run_action(&mut self, label: String, action: Action, state: &mut AppState) {
        if self.worker.is_some() || self.prompt.is_some() {
            return;
        }
        match action {
            Action::Command(command) => self.load(Some(Work::Command(command))),
            Action::Confirm(command) => {
                self.prompt = Some(Prompt::Confirm(label, Work::Command(command)))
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
                Operation::ClearHistory => {
                    self.prompt = Some(Prompt::Confirm(label, Work::Clip(operation)));
                }
                Operation::Trash(_) => {
                    self.prompt = Some(Prompt::Confirm(
                        format!("Move to Trash {label}"),
                        Work::Clip(operation),
                    ));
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

fn toolbar_layout(status: Rect, buttons: Rect, count: usize) -> (Rect, Vec<Rect>) {
    if count <= 2 || buttons.width >= 84 || status.height < 2 {
        return (status, segments(buttons, count).to_vec());
    }
    let top = Rect {
        y: buttons.y - 1,
        ..buttons
    };
    let first = count.div_ceil(2);
    let mut positions = segments(top, first).to_vec();
    positions.extend(segments(buttons, count - first).iter().copied());
    (
        Rect {
            height: status.height - 1,
            ..status
        },
        positions,
    )
}

pub(crate) use devdots_desktop_panes::pane as group_box;

fn item_panes(view: View, area: Rect) -> Vec<(Rect, bool, &'static str)> {
    if matches!(view, View::Audio | View::Brightness) {
        let audio = view == View::Audio;
        let height = (if audio { 6u16 } else { 3 }).min(area.height.saturating_sub(3));
        let rows = Layout::vertical([Constraint::Length(height), Constraint::Min(0)]).split(area);
        return vec![
            (
                rows[0],
                true,
                if audio {
                    " Volume and mute "
                } else {
                    " Backlight level "
                },
            ),
            (
                rows[1],
                false,
                if audio {
                    " Audio devices "
                } else {
                    " Brightness presets "
                },
            ),
        ];
    }
    let name = match view {
        View::ClipboardTrash => " Deleted clips ",
        View::ClipboardPinned => " Pinned clips ",
        View::Clipboard | View::ClipboardDelete => " Clipboard items ",
        View::ClipboardWipe => " History cleanup ",
        View::Profile => " Profiles ",
        View::Wallpaper | View::LiveWallpaper => " Wallpaper collection ",
        View::Spotlight => " Search results ",
        View::Menu => " System panels ",
        _ => " Options ",
    };
    vec![(area, false, name)]
}

fn content(view: View, area: Rect) -> (Rect, Rect) {
    if view.clipboard() && view != View::ClipboardWipe && area.width >= 64 {
        let split = Layout::horizontal([Constraint::Min(1), Constraint::Length(32)]).split(area);
        (split[0], split[1])
    } else if view == View::Clipboard && area.height >= 10 {
        let split = Layout::vertical([Constraint::Fill(1); 2]).split(area);
        (split[0], split[1])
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
                if columns == 1 { height } else { height - 1 },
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

fn key_label(key: &Key) -> String {
    match key {
        Key::F(number) => format!("F{number}"),
        Key::Char(letter) => letter.to_ascii_uppercase().to_string(),
        Key::Enter => "Enter".into(),
        Key::Esc => "Esc".into(),
        Key::Delete => "Del".into(),
        _ => String::new(),
    }
}

impl Panel {
    fn toolbar(&self) -> Vec<(Key, &str)> {
        if let Some(prompt) = &self.prompt {
            let action = match prompt {
                Prompt::Confirm(..) => "Confirm",
                Prompt::Add => "Add",
                Prompt::Password(_) => "Connect",
            };
            return vec![(Key::Enter, action), (Key::Esc, "Cancel")];
        }
        let close = if self.return_to_menu {
            "Go back"
        } else {
            "Close"
        };
        if self.view == View::ClipboardTrash {
            return vec![
                (Key::Enter, "Restore"),
                (Key::Delete, "Purge"),
                (Key::F(7), "Empty Trash"),
                (Key::Esc, close),
            ];
        }
        if self.view.clipboard() {
            let pinned = self
                .visible()
                .get(self.selected)
                .and_then(|row| row.clip)
                .is_some_and(|clip| clip.pinned);
            return vec![
                (
                    Key::Enter,
                    if self.view == View::ClipboardDelete {
                        "Trash"
                    } else {
                        "Copy"
                    },
                ),
                (Key::F(2), "Add"),
                (Key::F(3), if pinned { "Unpin" } else { "Pin" }),
                (Key::Delete, "Trash"),
                (Key::Esc, close),
            ];
        }
        let mut actions = Vec::new();
        if self.view == View::Audio {
            actions.extend(
                self.rows
                    .iter()
                    .filter_map(|row| row.shortcut.clone().map(|key| (key, row.label.as_str()))),
            );
        }
        actions.extend([(Key::F(5), "Refresh"), (Key::Esc, close)]);
        actions
    }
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
        } else if self.view.network() {
            self.render_devices(frame, areas[1], areas[2]);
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
            frame.render_widget(Paragraph::new(caption).style(base), areas[1]);
            let (list, preview) = content(self.view, areas[2]);
            let pane_style = Style::default().fg(palette.accent);
            if !preview.is_empty() {
                let inner = group_box().inner(preview);
                if self.view.clipboard() {
                    frame.render_widget(
                        group_box().title(" Clip details ").border_style(pane_style),
                        preview,
                    );
                    if let Some(row) = rows.get(self.selected) {
                        let status = row.clip.map_or("", |clip| {
                            if clip.trashed {
                                "In Trash"
                            } else if clip.pinned {
                                "Pinned"
                            } else {
                                "In History"
                            }
                        });
                        let image_area = clip_preview_area(inner);
                        let image = preview_target(self.view, row, image_area);
                        let description = if image.is_some() {
                            format!("{status}\n{}", row.label)
                        } else {
                            format!("{status}\n\n{}", row.label)
                        };
                        frame.render_widget(
                            Paragraph::new(description)
                                .wrap(ratatui::widgets::Wrap { trim: true })
                                .style(base),
                            inner,
                        );
                        if let Some(target) = image {
                            self.preview.render(frame, image_area, &target);
                        }
                    }
                } else {
                    frame.render_widget(
                        group_box().title(" Preview ").border_style(pane_style),
                        preview,
                    );
                    if let Some(target) = rows
                        .get(self.selected)
                        .and_then(|row| preview_target(self.view, row, inner))
                    {
                        self.preview.render(frame, inner, &target);
                    }
                }
            }
            if self.view == View::Power {
                frame.render_widget(
                    group_box()
                        .title(" Session actions ")
                        .border_style(pane_style),
                    list,
                );
                for (index, ((row, (icon, detail)), card)) in rows
                    .iter()
                    .zip(POWER_CARDS)
                    .zip(power_cards(group_box().inner(list)))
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
            let items = if self.view == View::Power {
                Vec::new()
            } else {
                for (pane, _, title) in item_panes(self.view, list) {
                    frame.render_widget(group_box().title(title).border_style(pane_style), pane);
                }
                self.item_rows(list)
            };
            for (index, line) in items {
                let row = rows[index];
                let focused = index == self.selected;
                let y = line.y;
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
                    _ => "No items to show",
                };
                frame.render_widget(Paragraph::new(message).style(base), group_box().inner(list));
            }
        }
        let status = if self.worker.is_some() {
            let spinner = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
            let tick = (self.busy_since.elapsed().as_millis() / 80) as usize % spinner.len();
            format!("{}  {}", spinner[tick], self.status)
        } else if self.status.is_empty() {
            if self.view.clipboard() {
                "↑/↓ Select  ·  Enter Copy or Restore  ·  Tab / Shift+Tab Switch tabs  ·  F5 Refresh"
            } else if self.view.network() {
                "↑/↓ Select  ·  Tab Next list  ·  Enter Connect or Pair  ·  Del Remove  ·  F3 Password"
            } else if self.view == View::Power {
                "Arrow keys Select  ·  Enter or click to choose"
            } else {
                "↑/↓ Select  ·  Enter Activate  ·  Click a row to activate"
            }
            .into()
        } else {
            self.status.clone()
        };
        let actions = self.toolbar();
        let (status_area, buttons) = toolbar_layout(areas[3], areas[4], actions.len());
        let status = if self.view.clipboard() && self.prompt.is_none() {
            let separator = if status_area.height > 1 { "\n" } else { " · " };
            format!("Clipboard controls{separator}{status}")
        } else {
            status
        };
        frame.render_widget(
            Paragraph::new(status)
                .style(Style::default().fg(palette.muted))
                .wrap(ratatui::widgets::Wrap { trim: true }),
            status_area,
        );
        for ((key, caption), button) in actions.iter().zip(&buttons) {
            frame.render_widget(
                Paragraph::new(action_label(&key_label(key), caption, button.width)).style(base),
                *button,
            );
        }
    }

    fn after_render(&mut self, area: Rect, state: &mut AppState) {
        self.update_device_details();
        let (_, preview) = content(self.view, areas(area)[2]);
        let target = if self.prompt.is_some() || preview.is_empty() {
            None
        } else {
            let inner = group_box().inner(preview);
            let image_area = if self.view == View::Clipboard {
                clip_preview_area(inner)
            } else {
                inner
            };
            self.visible()
                .get(self.selected)
                .and_then(|row| preview_target(self.view, row, image_area))
        };
        self.preview.update(target);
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
            let selected_device = self
                .visible()
                .get(self.selected)
                .and_then(|row| row.device.as_ref())
                .map(|device| device.id.clone());
            self.device_details.clear();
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
                .or_else(|| {
                    selected_device.and_then(|id| {
                        visible.iter().position(|row| {
                            row.device.as_ref().is_some_and(|device| device.id == id)
                        })
                    })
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
            let actions = self.toolbar();
            let (_, buttons) = toolbar_layout(areas[3], areas[4], actions.len());
            for ((key, _), button) in actions.iter().zip(buttons) {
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
                return if self.click_device_panes(areas[2], point, state) {
                    EventOutcome::Consumed
                } else {
                    EventOutcome::Ignored
                };
            }
            let list = content(self.view, areas[2]).0;
            if self.prompt.is_none() && list.contains(point) {
                if self.view == View::Power {
                    if let Some(index) = power_cards(group_box().inner(list))
                        .iter()
                        .position(|card| card.contains(point))
                    {
                        self.selected = index;
                        self.activate(state);
                    }
                    return EventOutcome::Consumed;
                }
                if let Some((index, line)) = self
                    .item_rows(list)
                    .into_iter()
                    .find(|(_, line)| line.contains(point))
                {
                    self.selected = index;
                    let track = slider::track(line);
                    if let Some(Action::Level(level)) =
                        self.visible().get(index).map(|row| &row.action)
                    {
                        if track.contains(point) && self.worker.is_none() {
                            self.drag =
                                Some((*level, track, slider::value_at(track, *column, level.min)));
                        }
                    } else if self
                        .visible()
                        .get(index)
                        .is_some_and(|row| row.clip.is_none())
                    {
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
        let body = areas(state.dims)[2];
        let page = usize::from(if self.view.network() {
            self.network_page_height(body)
        } else {
            content(self.view, body).0.height.max(1)
        });
        match event {
            Event::Key(key) => match key.code {
                _ if self.clipboard_tab(&key.code)
                    || self.clip_key(key.code.clone())
                    || self.service_key(&key.code)
                    || self.adjust_level(&key.code)
                    || self.device_action(&key.code, state) => {}
                Key::Tab | Key::BackTab if self.view.network() => self.move_device_group(),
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
        device_details: network::Details::default(),
    };
    panel.load(None);
    app.add_component(Box::new(panel));
    app.run()
}
