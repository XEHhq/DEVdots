//! DEVdots settings config mode for Quick Shelf.
//!
//! A rofi-like terminal menu for editing DEVdots settings (wallpaper fill/fit,
//! animations/speed, UI opacity, cache daemon). Settings are persisted to
//! `$XDG_CONFIG_HOME/devdots/settings.toml` and follow dynamic theming from
//! the matugen palette.

use crate::config::colors_file;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, MouseButton,
        MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
    Frame, Terminal,
};
use std::io::{self, Stdout};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DevdotsSettings {
    pub wallpaper: WallpaperSettings,
    pub animations: AnimationSettings,
    pub ui: UISettings,
    pub cache_daemon: CacheDaemonSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WallpaperSettings {
    pub fill_mode: String,
    pub transition_type: String,
    pub transition_duration: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimationSettings {
    pub enabled: bool,
    pub speed: String,
    pub window_animations: bool,
    pub border_animation: bool,
    pub workspace_animation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UISettings {
    pub font_size: u32,
    pub opacity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CacheDaemonSettings {
    pub enabled: bool,
}

impl Default for DevdotsSettings {
    fn default() -> Self {
        Self {
            wallpaper: WallpaperSettings {
                fill_mode: "fill".into(),
                transition_type: "grow".into(),
                transition_duration: 1,
            },
            animations: AnimationSettings {
                enabled: true,
                speed: "normal".into(),
                window_animations: true,
                border_animation: true,
                workspace_animation: true,
            },
            ui: UISettings {
                font_size: 10,
                opacity: 0.90,
            },
            cache_daemon: CacheDaemonSettings { enabled: true },
        }
    }
}

/// Settings file path: `$XDG_CONFIG_HOME/devdots/settings.toml`.
pub fn settings_path() -> PathBuf {
    if let Ok(p) = std::env::var("DEVDOTTS_SETTINGS_PATH") {
        return PathBuf::from(p);
    }
    let config_home = glib::user_config_dir();
    config_home.join("devdots").join("settings.toml")
}

pub fn load_settings() -> DevdotsSettings {
    let path = settings_path();
    match fs::read_to_string(&path) {
        Ok(text) => match toml::from_str(&text) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("warn: failed to parse {}: {}", path.display(), e);
                DevdotsSettings::default()
            }
        },
        Err(_) => DevdotsSettings::default(),
    }
}

pub fn save_settings(settings: &DevdotsSettings) -> std::io::Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(settings).expect("settings serialize");
    fs::write(path, text)
}

/// Colors from the matugen env file, with dark defaults.
#[derive(Debug, Clone, Default)]
pub struct ThemeColors {
    pub background: String,
    pub foreground: String,
    pub accent: String,
    pub muted: String,
    pub selected: String,
    pub card: String,
}

impl ThemeColors {
    pub fn current() -> Self {
        let path = colors_file();
        match fs::read_to_string(&path) {
            Ok(text) => Self::from_css(&text),
            Err(_) => Self::dark_default(),
        }
    }

    fn from_css(css: &str) -> Self {
        let mut theme = Self::dark_default();
        for line in css.lines() {
            let line = line.trim();
            let Some((name, value)) = line
                .strip_prefix("@define-color ")
                .and_then(|l| l.split_once(' '))
            else {
                continue;
            };
            let value = value.trim().trim_end_matches(';');
            match name {
                "bg" => theme.background = value.to_string(),
                "fg" => theme.foreground = value.to_string(),
                "fg-muted" => theme.muted = value.to_string(),
                "selected" | "border-color" => theme.accent = value.to_string(),
                "card-bg" => theme.card = value.to_string(),
                _ => {}
            }
        }
        theme
    }

    fn dark_default() -> Self {
        Self {
            background: "#160d11".into(),
            foreground: "#f8e4df".into(),
            accent: "#d46478".into(),
            muted: "#d4a8a2".into(),
            selected: "#35182c".into(),
            card: "#261420".into(),
        }
    }
}

/// One editable setting row.
#[derive(Debug, Clone)]
pub struct SettingRow {
    pub label: &'static str,
    pub value: String,
    pub hint: &'static str,
    pub kind: SettingKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingKind {
    /// Cycle through a fixed list of options (next/prev).
    Cycle { options: &'static [&'static str] },
    /// Toggle true/false.
    Bool,
    /// Numeric step (up/down by 1).
    U32 { min: u32, max: u32 },
    /// Float step (up/down by 0.05).
    F32 { min: f32, max: f32 },
    /// Direct digit input (0-9).
    Digit { min: u32, max: u32 },
}

/// The config TUI application state.
pub struct ConfigApp {
    pub settings: DevdotsSettings,
    pub theme: ThemeColors,
    pub selected: usize,
    pub rows: Vec<SettingRow>,
    pub message: String,
}

impl ConfigApp {
    pub fn new() -> Self {
        let settings = load_settings();
        let theme = ThemeColors::current();
        let rows = Self::build_rows(&settings);
        Self {
            settings,
            theme,
            selected: 0,
            rows,
            message: "Ready".into(),
        }
    }

    fn build_rows(settings: &DevdotsSettings) -> Vec<SettingRow> {
        let w = &settings.wallpaper;
        let a = &settings.animations;
        let u = &settings.ui;
        let c = &settings.cache_daemon;
        vec![
            SettingRow {
                label: "fill_mode",
                value: w.fill_mode.clone(),
                hint: "fill | fit | stretch | center | tile",
                kind: SettingKind::Cycle {
                    options: &["fill", "fit", "stretch", "center", "tile"],
                },
            },
            SettingRow {
                label: "transition_type",
                value: w.transition_type.clone(),
                hint: "grow | wipe | fade",
                kind: SettingKind::Cycle {
                    options: &["grow", "wipe", "fade"],
                },
            },
            SettingRow {
                label: "transition_duration",
                value: w.transition_duration.to_string(),
                hint: "seconds (1-60)",
                kind: SettingKind::U32 { min: 1, max: 60 },
            },
            SettingRow {
                label: "animations_enabled",
                value: a.enabled.to_string(),
                hint: "true | false",
                kind: SettingKind::Bool,
            },
            SettingRow {
                label: "animation_speed",
                value: a.speed.clone(),
                hint: "slow | normal | fast",
                kind: SettingKind::Cycle {
                    options: &["slow", "normal", "fast"],
                },
            },
            SettingRow {
                label: "window_animations",
                value: a.window_animations.to_string(),
                hint: "true | false",
                kind: SettingKind::Bool,
            },
            SettingRow {
                label: "border_animation",
                value: a.border_animation.to_string(),
                hint: "true | false",
                kind: SettingKind::Bool,
            },
            SettingRow {
                label: "workspace_animation",
                value: a.workspace_animation.to_string(),
                hint: "true | false",
                kind: SettingKind::Bool,
            },
            SettingRow {
                label: "font_size",
                value: u.font_size.to_string(),
                hint: "pt (6-24)",
                kind: SettingKind::U32 { min: 6, max: 24 },
            },
            SettingRow {
                label: "opacity",
                value: format!("{:.2}", u.opacity),
                hint: "0.2 - 1.0",
                kind: SettingKind::F32 { min: 0.2, max: 1.0 },
            },
            SettingRow {
                label: "cache_daemon_enabled",
                value: c.enabled.to_string(),
                hint: "true | false",
                kind: SettingKind::Bool,
            },
        ]
    }

    pub fn current_row(&self) -> Option<&SettingRow> {
        self.rows.get(self.selected)
    }

    pub fn next(&mut self) {
        if !self.rows.is_empty() {
            self.selected = (self.selected + 1) % self.rows.len();
        }
    }

    pub fn prev(&mut self) {
        if !self.rows.is_empty() {
            self.selected = (self.selected + self.rows.len() - 1) % self.rows.len();
        }
    }

    pub fn cycle_value(&mut self, forward: bool) {
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        let label = row.label;
        let old_value = row.value.clone();
        let kind = row.kind;

        let new_value = match kind {
            SettingKind::Cycle { options } => {
                let idx = options.iter().position(|o| *o == old_value).unwrap_or(0);
                let next = if forward {
                    (idx + 1) % options.len()
                } else {
                    (idx + options.len() - 1) % options.len()
                };
                options[next].to_string()
            }
            SettingKind::Bool => {
                if old_value == "true" {
                    "false".into()
                } else {
                    "true".into()
                }
            }
            SettingKind::U32 { min, max } => {
                let val: u32 = old_value.parse().unwrap_or(min);
                let next = if forward {
                    val.saturating_add(1).min(max)
                } else {
                    val.saturating_sub(1).max(min)
                };
                next.to_string()
            }
            SettingKind::F32 { min, max } => {
                let val: f32 = old_value.parse().unwrap_or(min);
                let step = 0.05;
                let next = if forward {
                    (val + step).min(max)
                } else {
                    (val - step).max(min)
                };
                format!("{:.2}", next)
            }
            SettingKind::Digit { min, max } => {
                let val: u32 = old_value.parse().unwrap_or(min);
                let next = if forward {
                    val.saturating_add(1).min(max)
                } else {
                    val.saturating_sub(1).max(min)
                };
                next.to_string()
            }
        };

        if let Some(row) = self.rows.get_mut(self.selected) {
            row.value = new_value.clone();
        }
        self.apply_row_value(&label, &new_value);
    }

    pub fn set_digit(&mut self, digit: u32) {
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        if matches!(row.kind, SettingKind::Digit { .. }) {
            let label = row.label;
            if let Some(row) = self.rows.get_mut(self.selected) {
                row.value = digit.to_string();
            }
            self.apply_row_value(label, &digit.to_string());
        }
    }

    fn apply_row_value(&mut self, label: &str, value: &str) {
        match label {
            "fill_mode" => self.settings.wallpaper.fill_mode = value.to_string(),
            "transition_type" => self.settings.wallpaper.transition_type = value.to_string(),
            "transition_duration" => {
                self.settings.wallpaper.transition_duration = value.parse().unwrap_or(1);
            }
            "animations_enabled" => self.settings.animations.enabled = value == "true",
            "animation_speed" => self.settings.animations.speed = value.to_string(),
            "window_animations" => self.settings.animations.window_animations = value == "true",
            "border_animation" => self.settings.animations.border_animation = value == "true",
            "workspace_animation" => self.settings.animations.workspace_animation = value == "true",
            "font_size" => self.settings.ui.font_size = value.parse().unwrap_or(10),
            "opacity" => self.settings.ui.opacity = value.parse().unwrap_or(0.90),
            "cache_daemon_enabled" => self.settings.cache_daemon.enabled = value == "true",
            _ => {}
        }
        self.message = format!("{} set to {}", label, value);
    }

    pub fn save(&self) -> std::io::Result<()> {
        save_settings(&self.settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_round_trip() {
        let s = DevdotsSettings::default();
        let toml_str = toml::to_string(&s).unwrap();
        let back: DevdotsSettings = toml::from_str(&toml_str).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn cycle_wallpaper_fill_mode() {
        let mut app = ConfigApp::new();
        app.selected = 0;
        app.cycle_value(true);
        assert_eq!(app.rows[0].value, "fit");
        app.cycle_value(true);
        assert_eq!(app.rows[0].value, "stretch");
        app.cycle_value(false);
        assert_eq!(app.rows[0].value, "fit");
    }

    #[test]
    fn toggle_bool() {
        let mut app = ConfigApp::new();
        // animations_enabled is index 3
        app.selected = 3;
        assert_eq!(app.rows[3].value, "true");
        app.cycle_value(true);
        assert_eq!(app.rows[3].value, "false");
        app.cycle_value(true);
        assert_eq!(app.rows[3].value, "true");
    }

    #[test]
    fn theme_dark_default_when_no_css() {
        // Remove any matugen colors file so we hit the default path.
        let _ = std::env::remove_var("XDG_CONFIG_HOME");
        let theme = ThemeColors::current();
        assert!(!theme.background.is_empty());
        assert!(!theme.foreground.is_empty());
    }
}

fn parse_color(hex: &str) -> Color {
    let hex = hex.trim_start_matches('#');
    let hex = hex.get(..6).unwrap_or(hex);
    let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
    Color::Rgb(r, g, b)
}

fn theme_colors(theme: &ThemeColors) -> (Color, Color, Color, Color, Color) {
    (
        parse_color(&theme.background),
        parse_color(&theme.foreground),
        parse_color(&theme.accent),
        parse_color(&theme.muted),
        parse_color(&theme.selected),
    )
}

/// Run the DEVdots settings config TUI. Blocks until the user quits.
pub fn run_config_mode() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_config_app(&mut terminal);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    result
}

fn run_config_app(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> io::Result<()> {
    let mut app = ConfigApp::new();

    loop {
        app.theme = ThemeColors::current();

        terminal.draw(|f| draw_config(f, &app))?;

        if event::poll(std::time::Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('j') | KeyCode::Down => app.next(),
                    KeyCode::Char('k') | KeyCode::Up => app.prev(),
                    KeyCode::Char('h') | KeyCode::Left => app.cycle_value(false),
                    KeyCode::Char('l') | KeyCode::Right => app.cycle_value(true),
                    KeyCode::Enter | KeyCode::Char(' ') => app.cycle_value(true),
                    KeyCode::Char(c) if c.is_ascii_digit() => {
                        app.set_digit(c.to_digit(10).unwrap_or(0));
                    }
                    KeyCode::Char('s') => {
                        if let Err(e) = app.save() {
                            app.message = format!("Save failed: {e}");
                        } else {
                            app.message = "Settings saved".into();
                        }
                    }
                    _ => {}
                },
                Event::Mouse(mouse) => match mouse.kind {
                    MouseEventKind::Down(MouseButton::Left) => {
                        let row = usize::from(mouse.row.saturating_sub(2));
                        if row < app.rows.len() {
                            app.selected = row;
                        }
                    }
                    MouseEventKind::ScrollUp => app.prev(),
                    MouseEventKind::ScrollDown => app.next(),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    app.save()?;
    Ok(())
}

fn draw_config(f: &mut Frame, app: &ConfigApp) {
    let (bg, fg, accent, muted, selected) = theme_colors(&app.theme);

    let header_style = Style::default()
        .bg(bg)
        .fg(accent)
        .add_modifier(Modifier::BOLD);
    let row_style = Style::default().bg(bg).fg(fg);
    let selected_style = Style::default()
        .bg(accent)
        .fg(bg)
        .add_modifier(Modifier::BOLD);
    let hint_style = Style::default().bg(bg).fg(muted);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // title
            Constraint::Min(0),    // list
            Constraint::Length(3), // footer
        ])
        .split(f.area());

    // Title
    let title = Paragraph::new(Span::styled(
        " DEVdots Config ",
        header_style.add_modifier(Modifier::BOLD),
    ))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(accent)),
    )
    .alignment(Alignment::Center);
    f.render_widget(title, chunks[0]);

    // Settings list
    let items: Vec<ListItem> = app
        .rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let is_selected = app.selected == i;
            let style = if is_selected {
                selected_style
            } else {
                row_style
            };
            let lines = vec![
                Line::from(Span::styled(
                    format!("  {}", row.label),
                    style.add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    format!("     {}  ({})", row.value, row.hint),
                    hint_style,
                )),
            ];
            ListItem::new(lines).style(style)
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(accent)),
        )
        .style(row_style);
    f.render_widget(list, chunks[1]);

    // Footer
    let footer_text = format!(
        " j/k or arrows: navigate  •  h/l or +/-: change  •  enter/space: cycle  •  s: save  •  q: quit and save"
    );
    let footer = Paragraph::new(Span::styled(footer_text, hint_style)).alignment(Alignment::Center);
    f.render_widget(footer, chunks[2]);

    // Message overlay
    if !app.message.is_empty() {
        let area = centered_rect(60, 20, f.area());
        f.render_widget(Clear, area);
        let msg = Paragraph::new(Span::styled(
            format!("  {}  ", app.message),
            Style::default()
                .bg(selected)
                .fg(bg)
                .add_modifier(Modifier::BOLD),
        ))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(accent)),
        )
        .alignment(Alignment::Center);
        f.render_widget(msg, area);
    }
}

/// Compute a centered rect occupying the given percent of the parent area.
fn centered_rect(
    percent_x: u16,
    percent_y: u16,
    r: ratatui::layout::Rect,
) -> ratatui::layout::Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
