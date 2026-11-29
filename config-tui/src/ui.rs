use crate::input::InputState;
use crate::input::Screen;
use crate::theme::Theme;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
    Frame, Terminal,
};

fn theme_colors(theme: &Theme) -> (Color, Color, Color, Color, Color) {
    (
        parse_color(&theme.background),
        parse_color(&theme.foreground),
        parse_color(&theme.color1),
        parse_color(&theme.color4),
        parse_color(&theme.color6),
    )
}

fn parse_color(hex: &str) -> Color {
    let hex = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
    Color::Rgb(r, g, b)
}

const GROUP_LABELS: [&str; 4] = ["Wallpaper", "Animations", "UI", "Cache daemon"];

const GROUP_DESC: [&str; 4] = [
    "fill / fit, transition type & duration",
    "enabled, speed, window / border / workspace",
    "font size, terminal opacity",
    "matugen palette pre-generation daemon",
];

pub fn draw(f: &mut Frame, state: &InputState, settings: &crate::app::Settings, theme: &Theme) {
    let (bg, fg, accent, blue, cyan) = theme_colors(theme);

    let base = Style::default().bg(bg).fg(fg);
    let header_style = Style::default()
        .bg(bg)
        .fg(accent)
        .add_modifier(Modifier::BOLD);
    let row_style = Style::default().bg(bg).fg(fg);
    let selected_style = Style::default()
        .bg(accent)
        .fg(bg)
        .add_modifier(Modifier::BOLD);
    let desc_style = Style::default().bg(bg).fg(cyan);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // title
            Constraint::Min(0),    // list
            Constraint::Length(3), // footer
        ])
        .split(f.size());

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
    let items: Vec<ListItem> = GROUP_LABELS
        .iter()
        .zip(GROUP_DESC.iter())
        .enumerate()
        .map(|(i, (label, desc))| {
            let is_selected = matches!(state.focus, InputState::Focus::MainRow(r) if r == i);
            let style = if is_selected {
                selected_style
            } else {
                row_style
            };
            let lines = vec![
                Line::from(Span::styled(
                    format!("  {}", label),
                    style.add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(format!("     {}", desc), desc_style)),
            ];
            ListItem::new(lines).style(style)
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(blue)),
        )
        .style(row_style);
    f.render_widget(list, chunks[1]);

    // Footer
    let footer_text = match state.screen {
        Screen::Main => {
            " j/k or arrows: navigate  •  enter/l: edit  •  b/h: back  •  q: quit  •  mouse: click a row"
        }
        Screen::Edit { .. } => {
            " b/h or left: back to list  •  q: quit"
        }
    };
    let footer = Paragraph::new(Span::styled(footer_text, desc_style)).alignment(Alignment::Center);
    f.render_widget(footer, chunks[2]);

    // Edit overlay
    if let Screen::Edit { group, index } = state.screen {
        let area = centered_rect(60, 70, f.size());
        f.render_widget(Clear, area);
        draw_edit_panel(f, area, *group, *index, settings, theme);
    }
}

fn draw_edit_panel(
    f: &mut Frame,
    area: ratatui::layout::Rect,
    group: usize,
    index: usize,
    settings: &crate::app::Settings,
    theme: &Theme,
) {
    let (bg, fg, accent, _blue, cyan) = theme_colors(theme);

    let (title, body) = match group {
        0 => ("Wallpaper", wallpaper_body(index, settings)),
        1 => ("Animations", animation_body(index, settings)),
        2 => ("UI", ui_body(index, settings)),
        3 => ("Cache daemon", cache_body(index, settings)),
        _ => ("Settings", vec![]),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(accent))
        .title(Span::styled(
            format!(" {} ", title),
            Style::default().fg(accent).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(bg));

    let paragraphs: Vec<Paragraph> = body
        .into_iter()
        .map(|(label, value, hint)| {
            Line::from(vec![
                Span::styled(format!("  {}: ", label), Style::default().fg(cyan)),
                Span::styled(value, Style::default().fg(fg).add_modifier(Modifier::BOLD)),
                Span::styled(format!("  ({})", hint), Style::default().fg(cyan)),
            ])
        })
        .map(|line| Paragraph::new(line).style(Style::default().bg(bg).fg(fg)))
        .collect();

    let constraints: Vec<Constraint> = paragraphs.iter().map(|_| Constraint::Length(1)).collect();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints.as_slice())
        .margin(1)
        .split(area);

    f.render_widget(block, area);
    for (i, p) in paragraphs.into_iter().enumerate() {
        f.render_widget(p, chunks[i]);
    }
}

fn wallpaper_body(index: usize, s: &crate::app::Settings) -> Vec<(String, String, String)> {
    let w = &s.wallpaper;
    match index {
        0 => vec![(
            "fill_mode".into(),
            w.fill_mode.clone(),
            "fill | fit | stretch | center | tile".into(),
        )],
        1 => vec![(
            "transition_type".into(),
            w.transition_type.clone(),
            "grow | wipe | fade".into(),
        )],
        2 => vec![(
            "transition_duration".into(),
            w.transition_duration.to_string(),
            "seconds".into(),
        )],
        _ => vec![],
    }
}

fn animation_body(index: usize, s: &crate::app::Settings) -> Vec<(String, String, String)> {
    let a = &s.animations;
    match index {
        0 => vec![(
            "enabled".into(),
            a.enabled.to_string(),
            "true | false".into(),
        )],
        1 => vec![(
            "speed".into(),
            a.speed.clone(),
            "slow | normal | fast".into(),
        )],
        2 => vec![(
            "window_animations".into(),
            a.window_animations.to_string(),
            "true | false".into(),
        )],
        3 => vec![(
            "border_animation".into(),
            a.border_animation.to_string(),
            "true | false".into(),
        )],
        4 => vec![(
            "workspace_animation".into(),
            a.workspace_animation.to_string(),
            "true | false".into(),
        )],
        _ => vec![],
    }
}

fn ui_body(index: usize, s: &crate::app::Settings) -> Vec<(String, String, String)> {
    let u = &s.ui;
    match index {
        0 => vec![("font_size".into(), u.font_size.to_string(), "pt".into())],
        1 => vec![("opacity".into(), u.opacity.to_string(), "0.0 - 1.0".into())],
        _ => vec![],
    }
}

fn cache_body(_index: usize, s: &crate::app::Settings) -> Vec<(String, String, String)> {
    let c = &s.cache_daemon;
    vec![(
        "enabled".into(),
        c.enabled.to_string(),
        "true | false".into(),
    )]
}

/// Compute a centered rect occupying the given percent of the parent area.
fn centered_rect(
    percent_x: u16,
    percent_y: u16,
    r: ratatui::layout::Rect,
) -> ratatui::layout::Rect {
    let popup_layout = Layout::default()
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
        .split(popup_layout[1])[1]
}
