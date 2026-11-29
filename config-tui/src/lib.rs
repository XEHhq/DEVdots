//! DEVdots config TUI library.
//!
//! A smart terminal user interface for editing DEVdots settings
//! (wallpaper fill/fit, animations/speed, dynamic theming) with mouse and
//! keyboard support. Settings are persisted to `config/settings.toml`.

pub mod app;
pub mod input;
pub mod theme;
pub mod ui;

use app::{load_settings, save_settings};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use input::{InputState, Screen};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use theme::Theme;

/// Run the config TUI. Entry point for the binary and usable programmatically.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = result {
        eprintln!("config-tui error: {}", err);
    }

    Ok(())
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> io::Result<()> {
    let mut settings = load_settings();
    let mut theme = Theme::current();
    let mut state = InputState::default();

    let (tx, rx) = mpsc::channel();
    thread::spawn(move || loop {
        if event::poll(Duration::from_millis(100)).unwrap_or(false) {
            // Read exactly one event per poll so we never block on a second
            // read() that may have nothing to return.
            if let Ok(evt) = event::read() {
                match evt {
                    Event::Key(key) => {
                        let _ = tx.send(InputEvent::Key(key));
                    }
                    Event::Mouse(mouse) => {
                        let _ = tx.send(InputEvent::Mouse(mouse));
                    }
                    _ => {}
                }
            }
        }
    });

    let mut last_tick = Instant::now();
    let tick_rate = Duration::from_millis(250);

    loop {
        theme = Theme::current();

        terminal.draw(|f| ui::draw(f, &state, &settings, &theme))?;

        let timeout = tick_rate.saturating_sub(last_tick.elapsed());
        if rx.recv_timeout(timeout).is_ok() {
            while let Ok(evt) = rx.try_recv() {
                match evt {
                    InputEvent::Key(key) => handle_key(key, &mut state, &mut settings),
                    InputEvent::Mouse(mouse) => state.handle_mouse(mouse),
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            last_tick = Instant::now();
        }

        if state.quit {
            save_settings(&settings)?;
            break;
        }
    }

    Ok(())
}

enum InputEvent {
    Key(event::KeyEvent),
    Mouse(crossterm::event::MouseEvent),
}

fn handle_key(key: event::KeyEvent, state: &mut InputState, settings: &mut app::Settings) {
    if key.modifiers == KeyModifiers::CONTROL && key.code == KeyCode::Char('c') {
        state.quit = true;
        return;
    }

    match state.screen {
        Screen::Main => {
            state.handle_key(key);
        }
        Screen::Edit { group, index } => {
            handle_edit_key(key, group, index, settings);
        }
    }
}

fn handle_edit_key(key: event::KeyEvent, group: usize, index: usize, settings: &mut app::Settings) {
    match key.code {
        KeyCode::Esc | KeyCode::Char('b') | KeyCode::Left => {
            // Back to main list; changes are kept in memory, saved on quit.
        }
        KeyCode::Char('q') | KeyCode::Char('c') if key.modifiers == KeyModifiers::CONTROL => {
            // handled globally
        }
        KeyCode::Char(c) => {
            toggle_or_cycle(group, index, c, settings);
        }
        KeyCode::Enter => {
            toggle_or_cycle(group, index, ' ', settings);
        }
        KeyCode::Up => {
            toggle_or_cycle(group, index, '-', settings);
        }
        KeyCode::Down => {
            toggle_or_cycle(group, index, '+', settings);
        }
        _ => {}
    }
}

fn toggle_or_cycle(group: usize, index: usize, key: char, settings: &mut app::Settings) {
    match group {
        0 => edit_wallpaper(index, key, &mut settings.wallpaper),
        1 => edit_animation(index, key, &mut settings.animations),
        2 => edit_ui(index, key, &mut settings.ui),
        3 => edit_cache(index, key, &mut settings.cache_daemon),
        _ => {}
    }
}

fn edit_wallpaper(index: usize, key: char, w: &mut app::WallpaperSettings) {
    match index {
        0 => {
            let options = ["fill", "fit", "stretch", "center", "tile"];
            let cur = options.iter().position(|o| *o == w.fill_mode).unwrap_or(0);
            let next = if key == '+' || key == ' ' {
                (cur + 1) % options.len()
            } else {
                (cur + options.len() - 1) % options.len()
            };
            w.fill_mode = options[next].into();
        }
        1 => {
            let options = ["grow", "wipe", "fade"];
            let cur = options
                .iter()
                .position(|o| *o == w.transition_type)
                .unwrap_or(0);
            let next = if key == '+' || key == ' ' {
                (cur + 1) % options.len()
            } else {
                (cur + options.len() - 1) % options.len()
            };
            w.transition_type = options[next].into();
        }
        2 => {
            if key == '+' || key == ' ' {
                w.transition_duration = w.transition_duration.saturating_add(1);
            } else if key == '-' {
                w.transition_duration = w.transition_duration.saturating_sub(1);
            } else if key.is_ascii_digit() {
                w.transition_duration = key.to_digit(10).unwrap_or(1);
            }
        }
        _ => {}
    }
}

fn edit_animation(index: usize, key: char, a: &mut app::AnimationSettings) {
    match index {
        0 => {
            if key == ' ' || key == '+' || key == '-' {
                a.enabled = !a.enabled;
            }
        }
        1 => {
            let options = ["slow", "normal", "fast"];
            let cur = options.iter().position(|o| *o == a.speed).unwrap_or(1);
            let next = if key == '+' || key == ' ' {
                (cur + 1) % options.len()
            } else {
                (cur + options.len() - 1) % options.len()
            };
            a.speed = options[next].into();
        }
        2 => {
            if key == ' ' || key == '+' || key == '-' {
                a.window_animations = !a.window_animations;
            }
        }
        3 => {
            if key == ' ' || key == '+' || key == '-' {
                a.border_animation = !a.border_animation;
            }
        }
        4 => {
            if key == ' ' || key == '+' || key == '-' {
                a.workspace_animation = !a.workspace_animation;
            }
        }
        _ => {}
    }
}

fn edit_ui(index: usize, key: char, u: &mut app::UISettings) {
    match index {
        0 => {
            if key.is_ascii_digit() {
                u.font_size = key.to_digit(10).unwrap_or(10).max(6).min(24);
            } else if key == '+' || key == ' ' {
                u.font_size = (u.font_size + 1).min(24);
            } else if key == '-' {
                u.font_size = u.font_size.saturating_sub(1).max(6);
            }
        }
        1 => {
            if key == '+' || key == ' ' {
                u.opacity = (u.opacity + 0.05).min(1.0);
            } else if key == '-' {
                u.opacity = (u.opacity - 0.05).max(0.2);
            }
        }
        _ => {}
    }
}

fn edit_cache(index: usize, key: char, c: &mut app::CacheDaemonSettings) {
    let _ = index;
    if key == ' ' || key == '+' || key == '-' {
        c.enabled = !c.enabled;
    }
}
