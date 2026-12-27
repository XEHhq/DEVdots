use super::{backend, Palette};
use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

#[derive(Clone, Copy)]
pub(super) enum Target {
    Output,
    Input,
    Backlight,
}

#[derive(Clone, Copy)]
pub(super) struct Level {
    pub target: Target,
    pub value: u16,
    pub min: u16,
}

impl Level {
    pub fn set(self, value: u16) -> backend::Invocation {
        let percent = format!("{}%", value.clamp(self.min, 100));
        match self.target {
            Target::Output => {
                backend::command("pactl", ["set-sink-volume", "@DEFAULT_SINK@", &percent])
            }
            Target::Input => {
                backend::command("pactl", ["set-source-volume", "@DEFAULT_SOURCE@", &percent])
            }
            Target::Backlight => backend::command(
                "brightnessctl",
                ["-c", "backlight", "--min-value=1", "set", &percent],
            ),
        }
    }
}

pub(super) fn track(line: Rect) -> Rect {
    let width = (line.width / 2).min(44);
    Rect {
        x: line.right().saturating_sub(width + 7).max(line.x),
        y: line.y,
        width: width.min(line.width.saturating_sub(7)),
        height: line.height,
    }
}

pub(super) fn value_at(track: Rect, x: u16, min: u16) -> u16 {
    let last = track.width.saturating_sub(1).max(1);
    let position = x.saturating_sub(track.x).min(last);
    (((u32::from(position) * 100 + u32::from(last) / 2) / u32::from(last)) as u16).max(min)
}

pub(super) fn draw(frame: &mut Frame<'_>, area: Rect, value: u16, palette: &Palette) {
    if area.is_empty() {
        return;
    }
    let last = area.width.saturating_sub(1);
    let thumb = (u32::from(value.min(100)) * u32::from(last) + 50) / 100;
    let active = Style::default()
        .fg(palette.accent)
        .add_modifier(Modifier::BOLD);
    let inactive = Style::default().fg(palette.muted);
    let mut spans = vec![
        Span::styled("━".repeat(thumb as usize), active),
        Span::styled("●", active),
        Span::styled("─".repeat(usize::from(last) - thumb as usize), inactive),
    ];
    spans.push(Span::styled(format!(" {value:>3}%"), active));
    frame.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect {
            width: area.width + 5,
            ..area
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_clamps_and_keeps_backlight_visible() {
        let t = Rect::new(20, 3, 21, 1);
        assert_eq!(value_at(t, 5, 1), 1);
        assert_eq!(value_at(t, 30, 0), 50);
        assert_eq!(value_at(t, 150, 0), 100);
    }
}
