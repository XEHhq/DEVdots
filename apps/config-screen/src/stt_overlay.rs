//! Small QuickShelf view of a running dictation session.
use crate::{notifications::Palette, settings::UserConfig};
use devdots_desktop_panes::pane;
use quickshelf::{App, AppState, Component, ComponentId, Event, EventOutcome};
use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    symbols::Marker,
    widgets::{
        canvas::{Canvas, Line},
        Gauge, Paragraph, Sparkline,
    },
    Frame,
};
use serde::Deserialize;
use std::{
    fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Phase {
    #[default]
    Starting,
    Recording,
    Transcribing,
    Done,
    Error,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Snapshot {
    phase: Phase,
    elapsed: u64,
    levels: Vec<u64>,
    waveform: Vec<f64>,
    progress: Option<u16>,
    message: String,
}

struct Overlay {
    session: PathBuf,
    waveform: bool,
    snapshot: Snapshot,
    next_update: Instant,
    finished_at: Option<Instant>,
    palette: Palette,
}

impl Component for Overlay {
    fn id(&self) -> ComponentId {
        ComponentId::new("dictation-overlay")
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, _: &AppState) {
        let palette = &self.palette;
        let base = Style::default().bg(palette.card).fg(palette.text);
        let accent = Style::default().fg(palette.accent);
        let hud = pane().title(" Dictation ").style(base).border_style(accent);
        let inner = hud.inner(area);
        frame.render_widget(hud, area);
        let rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .horizontal_margin(1)
        .split(inner);
        let status = match self.snapshot.phase {
            Phase::Starting => "Starting microphone…".into(),
            Phase::Recording => format!(
                "● Recording   {}:{:02}",
                self.snapshot.elapsed / 60,
                self.snapshot.elapsed % 60
            ),
            Phase::Transcribing => "Transcribing locally".into(),
            Phase::Done => "Dictation finished".into(),
            Phase::Error => "Dictation stopped".into(),
        };
        frame.render_widget(
            Paragraph::new(status).style(accent.add_modifier(Modifier::BOLD)),
            rows[0],
        );

        let hint = match self.snapshot.phase {
            Phase::Recording if self.waveform => {
                let waveform = &self.snapshot.waveform;
                let canvas = Canvas::default()
                    .background_color(palette.card)
                    .marker(Marker::Braille)
                    .x_bounds([0.0, waveform.len().max(2) as f64 - 1.0])
                    .y_bounds([-1.0, 1.0])
                    .paint(|ctx| {
                        ctx.draw(&Line {
                            x1: 0.0,
                            y1: 0.0,
                            x2: waveform.len().max(2) as f64 - 1.0,
                            y2: 0.0,
                            color: palette.muted,
                        });
                        for (i, pair) in waveform.windows(2).enumerate() {
                            ctx.draw(&Line {
                                x1: i as f64,
                                y1: pair[0],
                                x2: (i + 1) as f64,
                                y2: pair[1],
                                color: palette.accent,
                            });
                        }
                    });
                frame.render_widget(canvas, rows[1]);
                "Super+Ctrl+T to stop"
            }
            Phase::Recording => {
                let levels = &self.snapshot.levels;
                let bars: Vec<_> = (0..usize::from(rows[1].width))
                    .map(|column| {
                        levels
                            .get(column * levels.len() / usize::from(rows[1].width))
                            .copied()
                            .unwrap_or(0)
                    })
                    .collect();
                frame.render_widget(
                    Sparkline::default().data(&bars).max(100).style(accent),
                    rows[1],
                );
                "Super+Ctrl+T to stop"
            }
            Phase::Transcribing | Phase::Done => {
                let visualizer = rows[1];
                let line = Rect {
                    y: visualizer.y + visualizer.height.saturating_sub(1) / 2,
                    height: visualizer.height.min(1),
                    ..visualizer
                };
                let progress = if self.snapshot.phase == Phase::Done {
                    Some(100)
                } else {
                    self.snapshot.progress
                };
                if let Some(progress) = progress {
                    frame.render_widget(
                        Gauge::default()
                            .percent(progress.min(100))
                            .gauge_style(accent.add_modifier(Modifier::BOLD)),
                        line,
                    );
                } else {
                    frame.render_widget(
                        Paragraph::new("Preparing audio…")
                            .alignment(Alignment::Center)
                            .style(base),
                        line,
                    );
                }
                if self.snapshot.phase == Phase::Transcribing {
                    "Working offline"
                } else {
                    ""
                }
            }
            _ => "",
        };
        let message = if self.snapshot.message.is_empty() {
            hint
        } else {
            &self.snapshot.message
        };
        frame.render_widget(
            Paragraph::new(message).style(Style::default().fg(palette.muted)),
            rows[2],
        );
    }

    fn after_render(&mut self, _: Rect, state: &mut AppState) {
        let now = Instant::now();
        if now < self.next_update {
            return;
        }
        self.next_update = now + Duration::from_millis(70);
        if !self.session.is_dir() {
            state.running = false;
        } else if let Ok(data) = fs::read(self.session.join("state.json")) {
            if let Ok(snapshot) = serde_json::from_slice(&data) {
                self.snapshot = snapshot;
            }
        }
        if matches!(self.snapshot.phase, Phase::Done | Phase::Error)
            && now.duration_since(*self.finished_at.get_or_insert(now)) > Duration::from_secs(2)
        {
            state.running = false;
        }
    }

    fn handle_event(&mut self, _: &Event, _: &mut AppState) -> EventOutcome {
        EventOutcome::Ignored
    }
}

pub(crate) fn run(session: PathBuf) -> io::Result<()> {
    let config = UserConfig::load()?;
    let waveform = config.values()[config.key_index("stt_visualizer")?] == "waveform";
    let mut app = App::new()?;
    app.add_component(Box::new(Overlay {
        session,
        waveform,
        snapshot: Snapshot::default(),
        next_update: Instant::now(),
        finished_at: None,
        palette: Palette::load(),
    }));
    devdots_desktop_panes::run_popup(app)
}
