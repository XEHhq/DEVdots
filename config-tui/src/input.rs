use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};

/// The active screen of the config TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Main settings list with one row per setting group.
    Main,
    /// Editing a single setting value (focused row).
    Edit { group: usize, index: usize },
}

/// The currently focused item within a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// Focused row on the main settings list.
    MainRow(usize),
}

pub struct InputState {
    pub screen: Screen,
    pub focus: Focus,
    pub quit: bool,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            screen: Screen::Main,
            focus: Focus::MainRow(0),
            quit: false,
        }
    }
}

/// Number of setting groups shown on the main list.
const GROUP_COUNT: usize = 4; // wallpaper, animations, ui, cache-daemon

impl InputState {
    pub fn next_main_row(&mut self) {
        if let Focus::MainRow(i) = self.focus {
            self.focus = Focus::MainRow((i + 1) % GROUP_COUNT);
        }
    }

    pub fn prev_main_row(&mut self) {
        if let Focus::MainRow(i) = self.focus {
            self.focus = Focus::MainRow((i + GROUP_COUNT - 1) % GROUP_COUNT);
        }
    }

    pub fn current_row(&self) -> usize {
        match self.focus {
            Focus::MainRow(i) => i,
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('j') | KeyCode::Down => self.next_main_row(),
            KeyCode::Char('k') | KeyCode::Up => self.prev_main_row(),
            KeyCode::Enter => {
                self.screen = Screen::Edit {
                    group: self.current_row(),
                    index: 0,
                };
            }
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Char('b') => {
                self.screen = Screen::Main;
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.screen = Screen::Edit {
                    group: self.current_row(),
                    index: 0,
                };
            }
            _ => {}
        }
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
                // Row area: y positions start after the header (row 2).
                let row = mouse.row.saturating_sub(2);
                if row < GROUP_COUNT {
                    self.focus = Focus::MainRow(row);
                    self.screen = Screen::Edit {
                        group: row,
                        index: 0,
                    };
                }
            }
            _ => {}
        }
    }
}
