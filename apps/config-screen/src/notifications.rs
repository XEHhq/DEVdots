//! QuickShelf frontend for SwayNC's received-notification hooks.
use crate::system::group_box;
use devdots_desktop_panes::action_label;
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
    env, fs, io,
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
    palette: Palette,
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

pub(super) struct Palette {
    pub(super) surface: Color,
    pub(super) card: Color,
    pub(super) selected: Color,
    pub(super) text: Color,
    pub(super) selected_text: Color,
    pub(super) muted: Color,
    pub(super) accent: Color,
    pub(super) warning: Color,
    error: Color,
}

fn rgb(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(Color::Rgb(
        (value >> 16) as u8,
        (value >> 8) as u8,
        value as u8,
    ))
}

fn contrast(color: Color, background: Color) -> f64 {
    fn luminance(color: Color) -> f64 {
        let Color::Rgb(r, g, b) = color else {
            return 0.0;
        };
        [r, g, b]
            .into_iter()
            .zip([0.2126, 0.7152, 0.0722])
            .map(|(value, weight)| {
                let channel = f64::from(value) / 255.0;
                let linear = if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                };
                weight * linear
            })
            .sum()
    }
    let (a, b) = (luminance(color), luminance(background));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Palette {
    pub(super) fn load() -> Self {
        let theme = dirs::config_dir()
            .and_then(|dir| fs::read_to_string(dir.join("kitty/colors.conf")).ok())
            .unwrap_or_default();
        let get = |name, fallback| {
            theme
                .lines()
                .find_map(|line| {
                    let mut fields = line.split_whitespace();
                    (fields.next()? == name)
                        .then(|| rgb(fields.next().unwrap_or_default()))
                        .flatten()
                })
                .unwrap_or(fallback)
        };
        let surface = get("background", Color::Rgb(28, 32, 40));
        let card = get("color0", Color::Rgb(42, 48, 60));
        let selected = get("selection_background", Color::Rgb(55, 67, 85));
        let readable = |color, background| {
            let white = Color::Rgb(255, 255, 255);
            let black = Color::Rgb(0, 0, 0);
            if contrast(color, background) >= 4.5 {
                color
            } else if contrast(white, background) >= contrast(black, background) {
                white
            } else {
                black
            }
        };
        let foreground = get("foreground", Color::Rgb(245, 247, 251));
        Self {
            surface,
            card,
            selected,
            text: readable(foreground, card),
            selected_text: readable(foreground, selected),
            muted: readable(get("color7", foreground), surface),
            accent: readable(get("color4", Color::Rgb(140, 224, 246)), card),
            warning: readable(get("color2", Color::Rgb(255, 216, 120)), card),
            error: readable(get("color1", Color::Rgb(255, 148, 148)), card),
        }
    }
}

fn inset(area: Rect) -> Rect {
    area.inner(Margin::new(1, 0))
}

fn drawer_rows(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::vertical([
        Constraint::Length(2),
        Constraint::Percentage(46),
        Constraint::Min(3),
        Constraint::Length(4),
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

fn draw_card(frame: &mut Frame<'_>, area: Rect, notice: &Notice, close: bool, palette: &Palette) {
    frame.render_widget(
        Block::default().style(Style::default().bg(palette.card)),
        area,
    );
    let stripe = Rect {
        width: area.width.min(1),
        ..area
    };
    let title = single_line(&notice.title);
    let prefix = title
        .split(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or_default();
    let (accent, severity) = match prefix.to_ascii_lowercase().as_str() {
        "error" | "failed" | "failure" => (palette.error, "Error · "),
        "warning" | "warn" | "caution" => (palette.warning, "Warning · "),
        _ if notice.critical => (palette.error, "Urgent · "),
        _ => (palette.accent, ""),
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
        Paragraph::new(format!(" \u{f0f3}  {severity}{}", single_line(&notice.app)))
            .style(Style::default().fg(accent).add_modifier(Modifier::BOLD)),
        header[0],
    );
    if close {
        frame.render_widget(
            Paragraph::new("×").alignment(Alignment::Center).style(
                Style::default()
                    .fg(palette.selected_text)
                    .bg(palette.selected),
            ),
            header[1],
        );
    }
    frame.render_widget(
        Paragraph::new(format!(" {title}")).style(
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        ),
        rows[1],
    );
    frame.render_widget(
        Paragraph::new(notice.body.as_str())
            .wrap(Wrap { trim: true })
            .style(Style::default().fg(palette.text)),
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
        let palette = &self.palette;
        frame.render_widget(
            Block::default().style(Style::default().bg(palette.surface)),
            area,
        );
        if let Some(id) = self.popup {
            if let Some(notice) = self.history.entries.iter().find(|notice| notice.id == id) {
                draw_card(frame, area, notice, true, palette);
            }
            return;
        }

        let rows = drawer_rows(area);
        frame.render_widget(
            Paragraph::new(format!(
                " \u{f0f3}  Notifications   {}",
                self.history.entries.len()
            ))
            .style(
                Style::default()
                    .fg(palette.text)
                    .add_modifier(Modifier::BOLD),
            ),
            rows[0],
        );
        let border = Style::default().fg(palette.accent);
        frame.render_widget(group_box().title(" History ").border_style(border), rows[1]);
        frame.render_widget(group_box().title(" Details ").border_style(border), rows[2]);
        frame.render_widget(
            group_box().title(" Controls ").border_style(border),
            rows[3],
        );
        let history = group_box().inner(rows[1]);
        let details = group_box().inner(rows[2]);
        let controls = group_box().inner(rows[3]);
        let start = self.visible_start(history.height);
        for (row, (index, item)) in self
            .list
            .items
            .iter()
            .enumerate()
            .skip(start)
            .take(history.height.into())
            .enumerate()
        {
            let line = Rect {
                y: history.y + row as u16,
                height: 1,
                ..history
            };
            let active = index == self.list.selected;
            frame.render_widget(
                Paragraph::new(format!("{} {item}", if active { "›" } else { " " })).style(
                    Style::default()
                        .fg(if active {
                            palette.selected_text
                        } else {
                            palette.muted
                        })
                        .bg(if active {
                            palette.selected
                        } else {
                            palette.surface
                        }),
                ),
                line,
            );
        }
        if let Some(notice) = self.history.entries.get(self.list.selected) {
            draw_card(frame, details, notice, false, palette);
        } else {
            frame.render_widget(
                Paragraph::new("No notifications").style(Style::default().fg(palette.muted)),
                details,
            );
        }
        for ((key, label), &button) in [("D", "Dismiss"), ("C", "Clear all"), ("Esc", "Close")]
            .iter()
            .zip(toolbar(controls).iter())
        {
            frame.render_widget(
                Paragraph::new(action_label(key, label, button.width))
                    .alignment(Alignment::Center)
                    .style(Style::default().bg(palette.card).fg(palette.accent)),
                button,
            );
        }
        state.render_notice(
            frame,
            Rect {
                y: controls.y + 1,
                height: controls.height.saturating_sub(1),
                ..controls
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
            let history = group_box().inner(areas[1]);
            if history.contains(point) {
                let index = self.visible_start(history.height) + usize::from(*row - history.y);
                if index < self.list.items.len() {
                    self.list.selected = index;
                    return EventOutcome::Consumed;
                }
            }
            for (action, button) in ['d', 'c', 'q']
                .into_iter()
                .zip(toolbar(group_box().inner(areas[3])).iter())
            {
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
        palette: Palette::load(),
    };
    drawer.list.focused = true;
    drawer.update()?;
    let mut app = App::new()?;
    app.add_component(Box::new(drawer));
    devdots_desktop_panes::run_popup(app)
}
