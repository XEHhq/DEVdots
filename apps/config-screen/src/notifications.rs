//! QuickShelf frontend for SwayNC's received-notification hooks.
use quickshelf::{
    components::List,
    event::{KeyEventCode, MouseButton, MouseCodeEvent},
    state::AppState,
    storage, App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Alignment, Constraint, Layout, Margin, Position, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Paragraph, Wrap},
    Frame,
};
use serde::{Deserialize, Serialize};
use std::{
    env, io,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

#[derive(Clone, Default, Serialize, Deserialize)]
struct History {
    entries: Vec<Notice>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Notice {
    id: u32,
    app: String,
    title: String,
    body: String,
    #[serde(default)]
    critical: bool,
}

fn history_path() -> io::Result<PathBuf> {
    let Some(runtime) = env::var_os("XDG_RUNTIME_DIR") else {
        return Err(io::Error::other("Missing XDG_RUNTIME_DIR"));
    };
    Ok(PathBuf::from(runtime).join("devdots/notifications.toml"))
}

fn text(name: &str, limit: usize) -> String {
    env::var(name)
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(limit)
        .collect()
}

pub fn receive() -> io::Result<()> {
    let id = env::var("SWAYNC_ID")
        .ok()
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| io::Error::other("Missing SwayNC notification ID"))?;
    let notice = Notice {
        id,
        app: text("SWAYNC_APP_NAME", 120),
        title: text("SWAYNC_SUMMARY", 240),
        body: text("SWAYNC_BODY", 4096),
        critical: text("SWAYNC_URGENCY", 64)
            .to_ascii_lowercase()
            .contains("critical"),
    };
    storage::update(&history_path()?, |history: &mut History| {
        history.entries.retain(|old| old.id != id);
        history.entries.insert(0, notice);
        history.entries.truncate(100);
        Ok(())
    })
}

struct Drawer {
    path: PathBuf,
    history: History,
    list: List,
    popup: Option<u32>,
    expires: Instant,
    refresh: Instant,
}

impl Drawer {
    fn update(&mut self) -> io::Result<()> {
        let selected = self
            .history
            .entries
            .get(self.list.selected)
            .map(|notice| notice.id);
        self.history = storage::load(&self.path)?;
        self.list.items = self
            .history
            .entries
            .iter()
            .map(|notice| format!("{} · {}", notice.app, notice.title.replace('\n', " ")))
            .collect();
        self.list.selected = selected
            .and_then(|id| {
                self.history
                    .entries
                    .iter()
                    .position(|notice| notice.id == id)
            })
            .unwrap_or_else(|| {
                self.list
                    .selected
                    .min(self.list.items.len().saturating_sub(1))
            });
        Ok(())
    }

    fn clear(&mut self, id: Option<u32>) -> io::Result<()> {
        let mut cmd = Command::new("swaync-client");
        if let Some(id) = id {
            cmd.arg("--close").arg(id.to_string());
        } else {
            cmd.arg("--close-all");
        }
        if !cmd.output()?.status.success() {
            return Err(io::Error::other("SwayNC could not dismiss notifications"));
        }
        storage::update(&self.path, |history: &mut History| {
            history
                .entries
                .retain(|notice| id.is_some_and(|id| notice.id != id));
            Ok(())
        })?;
        self.update()
    }
}

const SURFACE: Color = Color::Rgb(28, 32, 40);
const CARD: Color = Color::Rgb(42, 48, 60);
const SELECTED: Color = Color::Rgb(55, 67, 85);
const TEXT: Color = Color::Rgb(245, 247, 251);
const MUTED: Color = Color::Rgb(184, 196, 213);
const ACCENT: Color = Color::LightCyan;

fn inset(area: Rect) -> Rect {
    area.inner(Margin::new(1, 0))
}

fn drawer_rows(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::vertical([
        Constraint::Length(2),
        Constraint::Percentage(46),
        Constraint::Min(3),
        Constraint::Length(2),
    ])
    .split(inset(area))
}

fn toolbar(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::horizontal([
        Constraint::Ratio(1, 3),
        Constraint::Ratio(1, 3),
        Constraint::Ratio(1, 3),
    ])
    .split(Rect {
        height: area.height.min(1),
        ..area
    })
}

fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn draw_card(frame: &mut Frame<'_>, area: Rect, notice: &Notice, close: bool) {
    frame.render_widget(Block::default().style(Style::default().bg(CARD)), area);
    let stripe = Rect {
        width: area.width.min(1),
        ..area
    };
    let accent = if notice.critical {
        Color::LightRed
    } else {
        ACCENT
    };
    frame.render_widget(Block::default().style(Style::default().bg(accent)), stripe);
    let inner = inset(area);
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .split(inner);
    let header = Layout::horizontal([
        Constraint::Min(1),
        Constraint::Length(if close { 3 } else { 0 }),
    ])
    .split(rows[0]);
    frame.render_widget(
        Paragraph::new(format!(" \u{f0f3}  {}", single_line(&notice.app)))
            .style(Style::default().fg(accent).add_modifier(Modifier::BOLD)),
        header[0],
    );
    if close {
        frame.render_widget(
            Paragraph::new("×")
                .alignment(Alignment::Center)
                .style(Style::default().fg(TEXT).bg(SELECTED)),
            header[1],
        );
    }
    frame.render_widget(
        Paragraph::new(format!(" {}", single_line(&notice.title)))
            .style(Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
        rows[1],
    );
    frame.render_widget(
        Paragraph::new(notice.body.as_str())
            .wrap(Wrap { trim: true })
            .style(Style::default().fg(TEXT)),
        inset(rows[2]),
    );
}

impl Drawer {
    fn visible_start(&self, height: u16) -> usize {
        let height = usize::from(height);
        self.list
            .selected
            .saturating_add(1)
            .saturating_sub(height)
            .min(self.history.entries.len().saturating_sub(height))
    }

    fn act(&mut self, action: char, state: &mut AppState) -> EventOutcome {
        let result = match action {
            'q' => {
                state.running = false;
                return EventOutcome::Consumed;
            }
            'd' => {
                let Some(notice) = self.history.entries.get(self.list.selected) else {
                    return EventOutcome::Consumed;
                };
                self.clear(Some(notice.id))
            }
            'c' => self.clear(None),
            _ => return EventOutcome::Ignored,
        };
        if let Err(error) = result {
            state.set_message(error.to_string());
        }
        EventOutcome::Consumed
    }
}

impl Component for Drawer {
    fn id(&self) -> ComponentId {
        ComponentId::new("notifications")
    }
    fn wants_focus(&self) -> bool {
        true
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        frame.render_widget(Block::default().style(Style::default().bg(SURFACE)), area);
        if let Some(id) = self.popup {
            if let Some(notice) = self.history.entries.iter().find(|notice| notice.id == id) {
                draw_card(frame, area, notice, true);
            }
            return;
        }

        let rows = drawer_rows(area);
        frame.render_widget(
            Paragraph::new(format!(
                " \u{f0f3}  Notifications   {}",
                self.history.entries.len()
            ))
            .style(Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
            rows[0],
        );
        let start = self.visible_start(rows[1].height);
        for (row, (index, item)) in self
            .list
            .items
            .iter()
            .enumerate()
            .skip(start)
            .take(rows[1].height.into())
            .enumerate()
        {
            let line = Rect {
                y: rows[1].y + row as u16,
                height: 1,
                ..rows[1]
            };
            let active = index == self.list.selected;
            frame.render_widget(
                Paragraph::new(format!("{} {item}", if active { "›" } else { " " })).style(
                    Style::default()
                        .fg(if active { TEXT } else { MUTED })
                        .bg(if active { SELECTED } else { SURFACE }),
                ),
                line,
            );
        }
        if let Some(notice) = self.history.entries.get(self.list.selected) {
            draw_card(frame, rows[2], notice, false);
        } else {
            frame.render_widget(
                Paragraph::new("No notifications").style(Style::default().fg(MUTED)),
                rows[2],
            );
        }
        for (label, &button) in ["Dismiss (D)", "Clear all (C)", "Close (Esc)"]
            .iter()
            .zip(toolbar(rows[3]).iter())
        {
            frame.render_widget(
                Paragraph::new(*label)
                    .alignment(Alignment::Center)
                    .style(Style::default().bg(CARD).fg(ACCENT)),
                button,
            );
        }
        state.render_notice(
            frame,
            Rect {
                y: rows[3].y + 1,
                height: rows[3].height.saturating_sub(1),
                ..rows[3]
            },
            "↑/↓ Browse   •   Click a notification to read",
        );
    }

    fn after_render(&mut self, _: Rect, state: &mut AppState) {
        let now = Instant::now();
        if self.popup.is_some() {
            if now >= self.expires {
                state.running = false;
            }
        } else if now >= self.refresh {
            self.refresh = now + Duration::from_millis(300);
            if let Err(error) = self.update() {
                state.set_message(error.to_string());
            }
        }
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        if let Event::Key(key) = event {
            return match key.code {
                KeyEventCode::Esc | KeyEventCode::Char('q') => self.act('q', state),
                KeyEventCode::Char(action @ ('d' | 'c')) if self.popup.is_none() => {
                    self.act(action, state)
                }
                _ if self.popup.is_none() => self.list.handle_event(event, state),
                _ => EventOutcome::Ignored,
            };
        }
        if let Event::Mouse(MouseCodeEvent::Press {
            button: MouseButton::Left,
            row,
            column,
        }) = event
        {
            if self.popup.is_some() {
                if *row == state.dims.y && *column >= state.dims.right().saturating_sub(4) {
                    return self.act('q', state);
                }
                return EventOutcome::Ignored;
            }
            let point = Position::new(*column, *row);
            let areas = drawer_rows(state.dims);
            if areas[1].contains(point) {
                let index = self.visible_start(areas[1].height) + usize::from(*row - areas[1].y);
                if index < self.list.items.len() {
                    self.list.selected = index;
                    return EventOutcome::Consumed;
                }
            }
            for (action, button) in ['d', 'c', 'q'].into_iter().zip(toolbar(areas[3]).iter()) {
                if button.contains(point) {
                    return self.act(action, state);
                }
            }
        }
        if self.popup.is_none()
            && matches!(
                event,
                Event::Mouse(MouseCodeEvent::WheelUp { .. } | MouseCodeEvent::WheelDown { .. })
            )
        {
            return self.list.handle_event(event, state);
        }
        EventOutcome::Ignored
    }
}

pub fn run(popup: Option<u32>) -> io::Result<()> {
    let now = Instant::now();
    let mut drawer = Drawer {
        path: history_path()?,
        history: History::default(),
        list: List::new("notification-history"),
        popup,
        expires: now + Duration::from_secs(5),
        refresh: now,
    };
    drawer.list.focused = true;
    drawer.update()?;
    let mut app = App::new()?;
    app.add_component(Box::new(drawer));
    app.run()
}
