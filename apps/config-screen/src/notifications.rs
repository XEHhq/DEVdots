//! QuickShelf frontend for SwayNC's received-notification hooks.
use quickshelf::{
    components::{List, Panel},
    event::KeyEventCode,
    state::AppState,
    storage, App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    widgets::{Paragraph, Wrap},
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

impl Component for Drawer {
    fn id(&self) -> ComponentId {
        ComponentId::new("notifications")
    }
    fn wants_focus(&self) -> bool {
        true
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        Panel::new("notification-panel")
            .title(" Notifications ")
            .render(frame, area, state);
        let inner = area.inner(ratatui::layout::Margin::new(1, 1));
        let selected = match self.popup {
            Some(id) => self.history.entries.iter().find(|notice| notice.id == id),
            None => self.history.entries.get(self.list.selected),
        };
        let content = selected.map_or_else(
            || "No notifications".into(),
            |notice| format!("{}\n{}\n{}", notice.app, notice.title, notice.body),
        );
        if self.popup.is_some() {
            frame.render_widget(Paragraph::new(content).wrap(Wrap { trim: true }), inner);
        } else {
            let rows = Layout::vertical([
                Constraint::Percentage(55),
                Constraint::Min(1),
                Constraint::Length(1),
            ])
            .split(inner);
            self.list.render(frame, rows[0], state);
            frame.render_widget(Paragraph::new(content).wrap(Wrap { trim: true }), rows[1]);
            state.render_notice(
                frame,
                rows[2],
                "↑/↓ Browse   d Dismiss   c Clear all   Esc Close",
            );
        }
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
            let result = match key.code {
                KeyEventCode::Esc | KeyEventCode::Char('q') => {
                    state.running = false;
                    return EventOutcome::Consumed;
                }
                KeyEventCode::Char('d') => {
                    let Some(notice) = self.history.entries.get(self.list.selected) else {
                        return EventOutcome::Consumed;
                    };
                    self.clear(Some(notice.id))
                }
                KeyEventCode::Char('c') => self.clear(None),
                _ => return self.list.handle_event(event, state),
            };
            if let Err(error) = result {
                state.set_message(error.to_string());
            }
            return EventOutcome::Consumed;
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
        expires: now + Duration::from_secs(4),
        refresh: now,
    };
    drawer.list.focused = true;
    drawer.update()?;
    let mut app = App::new()?;
    app.add_component(Box::new(drawer));
    app.run()
}
