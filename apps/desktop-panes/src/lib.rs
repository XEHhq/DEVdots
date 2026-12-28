//! Shared pane chrome and desktop lifecycle for DEVdots applications.
mod popup_close;
pub use popup_close::run_popup;
use ratatui::{
    style::{Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders},
};

pub fn pane() -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title_style(Style::default().add_modifier(Modifier::BOLD))
}

pub fn action_label(key: &str, action: &str, width: u16) -> Line<'static> {
    let full = Line::from(format!("[{key} to {action}]"));
    if full.width() <= usize::from(width) {
        return full;
    }
    let compact = Line::from(format!("[{key} {action}]"));
    if compact.width() <= usize::from(width) {
        compact
    } else {
        let action_only = Line::from(format!("[{action}]"));
        if action_only.width() <= usize::from(width) {
            action_only
        } else {
            Line::from(format!("[{key}]"))
        }
    }
}
