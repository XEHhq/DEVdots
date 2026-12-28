//! Shared pane chrome for DEVdots applications.
use ratatui::{
    style::{Modifier, Style},
    widgets::{Block, BorderType, Borders},
};

pub fn pane() -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title_style(Style::default().add_modifier(Modifier::BOLD))
}
