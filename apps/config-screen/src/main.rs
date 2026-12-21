//! DEVdots configuration screen and its headless command interface.

use quickshelf::{
    components::{Input, List, Panel},
    event::{KeyEventCode, MouseButton, MouseCodeEvent},
    state::AppState,
    App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    widgets::Paragraph,
    Frame,
};
use std::io;
mod settings;
use settings::{
    apply_wallpaper, choices, invalid, save_changes, set_system_browser, validate, Preview,
    UserConfig, KEYS,
};

const THEMES: [&str; 7] = [
    "catppuccin",
    "tokyonight",
    "nord",
    "dracula",
    "gruvbox",
    "everforest",
    "rose-pine",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Gui,
    Defaults,
    Themes,
    Wallpaper,
    Animations,
    Keybinds,
}

impl Section {
    const ALL: [Self; 6] = [
        Self::Gui,
        Self::Defaults,
        Self::Themes,
        Self::Wallpaper,
        Self::Animations,
        Self::Keybinds,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Gui => "GUI",
            Self::Defaults => "Defaults",
            Self::Themes => "Themes",
            Self::Wallpaper => "Wallpaper",
            Self::Animations => "Animations",
            Self::Keybinds => "Keybinds",
        }
    }

    fn fields(self) -> &'static [(usize, &'static str)] {
        match self {
            Self::Gui => &[
                (1, "Font preference"),
                (23, "Active opacity"),
                (24, "Inactive opacity"),
                (25, "Keyboard layout"),
                (26, "Natural scrolling"),
            ],
            Self::Defaults => &[
                (2, "Terminal"),
                (3, "Editor"),
                (5, "Default browser (.desktop ID)"),
                (6, "File manager"),
            ],
            Self::Wallpaper => &[
                (4, "Wallpaper path"),
                (7, "Fit mode"),
                (8, "Transition"),
                (9, "Duration in seconds"),
                (22, "Transition origin"),
            ],
            Self::Animations => &[
                (10, "Animations enabled"),
                (11, "Speed"),
                (12, "Window style"),
                (13, "Workspace style"),
                (19, "Animate windows"),
                (20, "Animate borders"),
                (21, "Animate workspaces"),
            ],
            Self::Keybinds => &[
                (14, "Open terminal"),
                (15, "Open browser"),
                (16, "Open files"),
                (17, "Open settings"),
                (18, "Close window"),
            ],
            Self::Themes => &[],
        }
    }
}

struct ConfigScreen {
    original: UserConfig,
    section: Section,
    fields: Vec<Input>,
    themes: List,
    focus: usize,
    history: Vec<(usize, String)>,
    preview: Preview,
    confirm_discard: bool,
}

impl ConfigScreen {
    fn new() -> io::Result<Self> {
        let original = UserConfig::load()?;
        let mut fields: Vec<_> = KEYS
            .iter()
            .zip(original.values())
            .map(|(&key, value)| {
                let mut field = Input::new(key).placeholder("value");
                field.value = value.into();
                field.cursor = value.len();
                field
            })
            .collect();
        fields[1].focused = true;
        let mut themes = List::new("themes").with_items(&THEMES);
        themes.focused = true;
        themes.selected = THEMES
            .iter()
            .position(|&theme| theme == original.values()[0])
            .unwrap_or(0);
        Ok(Self {
            original,
            section: Section::Gui,
            fields,
            themes,
            focus: 1,
            history: Vec::new(),
            preview: Preview::default(),
            confirm_discard: false,
        })
    }

    fn focus(&mut self, index: usize) {
        self.fields[self.focus].focused = false;
        self.focus = index;
        self.fields[index].focused = true;
    }

    fn switch_section(&mut self, section: Section) {
        self.section = section;
        if let Some(&(index, _)) = section.fields().first() {
            self.focus(index);
        }
    }

    fn field_rows(&self, body: Rect) -> impl Iterator<Item = (usize, &'static str, Rect)> {
        let fields = self.section.fields();
        let focused = fields
            .iter()
            .position(|&(index, _)| index == self.focus)
            .unwrap_or(0);
        let count = usize::from((body.height / 4).max(1));
        let start = focused.saturating_sub(count - 1);
        fields
            .iter()
            .skip(start)
            .take(count)
            .enumerate()
            .map(move |(row, &(index, label))| {
                let offset = row as u16 * 4;
                (
                    index,
                    label,
                    Rect::new(
                        body.x,
                        body.y + offset,
                        body.width,
                        body.height.saturating_sub(offset).min(4),
                    ),
                )
            })
    }

    fn update_warning(&self, state: &mut AppState) {
        if self
            .fields
            .iter()
            .zip(self.original.values())
            .any(|(field, old)| field.value != old)
        {
            state.warn(if self.confirm_discard {
                "Unsaved changes. Press Esc again to discard, or Ctrl+S to save."
            } else {
                "Unsaved changes"
            });
        } else {
            state.clear_warning();
        }
    }

    fn set_value(&mut self, index: usize, value: String) {
        self.fields[index].cursor = value.len();
        self.fields[index].value = value;
    }

    fn draft(&self) -> UserConfig {
        let mut draft = self.original.clone();
        for (index, value) in self.fields.iter().enumerate() {
            if value.value != self.original.values()[index] && validate(index, &value.value).is_ok()
            {
                draft.set(index, value.value.clone());
            }
        }
        draft
    }

    fn preview_field(&mut self, index: usize, state: &mut AppState) {
        let result = validate(index, &self.fields[index].value)
            .and_then(|()| self.preview.apply(&self.original, &self.draft(), index));
        match result {
            Ok(()) => state.set_message("Preview ready. Ctrl+S to save."),
            Err(error) => state.set_message(error.to_string()),
        }
    }

    fn save_with_feedback(&mut self, state: &mut AppState) -> EventOutcome {
        state.set_message(match self.save() {
            Ok(()) => "Configuration saved".into(),
            Err(error) => error.to_string(),
        });
        self.update_warning(state);
        EventOutcome::Consumed
    }

    fn save(&mut self) -> io::Result<()> {
        let previous = self.original.values();
        let changes: Vec<_> = self
            .fields
            .iter()
            .enumerate()
            .filter(|(index, field)| field.value != previous[*index])
            .map(|(index, field)| (index, field.value.clone()))
            .collect();
        if changes.is_empty() {
            return Ok(());
        }
        let browser = changes.iter().any(|(index, _)| *index == 5);
        let wallpaper = changes
            .iter()
            .any(|(index, _)| matches!(index, 4 | 7..=9 | 22));
        let hypr = changes
            .iter()
            .any(|(index, _)| matches!(index, 2 | 5 | 6 | 10..=21 | 23..=26));
        self.original = save_changes(changes)?;
        self.history.clear();
        self.confirm_discard = false;
        let values = self.original.values().map(str::to_owned);
        for (index, value) in values.into_iter().enumerate() {
            self.set_value(index, value);
        }
        let apply = (|| {
            self.preview.finish(None)?;
            if hypr && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
                settings::desktop_command("hyprctl", &["reload"])?;
            }
            if wallpaper {
                apply_wallpaper(&self.original)?;
            }
            if browser {
                set_system_browser(self.original.values()[5])?;
            }
            Ok::<_, io::Error>(())
        })();
        apply
            .map_err(|error| io::Error::other(format!("Saved, but desktop update failed: {error}")))
    }
}

fn key_index(key: &str) -> io::Result<usize> {
    KEYS.iter()
        .position(|&candidate| candidate == key)
        .ok_or_else(|| invalid(format!("unknown config key '{key}'")))
}

fn sections(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .margin(1)
    .split(area)
}

fn theme_layout(body: Rect) -> std::rc::Rc<[Rect]> {
    Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(body)
}

fn tabs(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::horizontal([Constraint::Ratio(1, 6); 6]).split(Rect {
        height: area.height.min(1),
        ..area
    })
}

fn actions(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::horizontal([Constraint::Ratio(1, 2); 2]).split(Rect {
        y: area.y + area.height.min(1),
        height: area.height.saturating_sub(1).min(1),
        ..area
    })
}

fn clicked(event: &Event) -> Option<Position> {
    match event {
        Event::Mouse(MouseCodeEvent::Press {
            button: MouseButton::Left,
            column,
            row,
        }) => Some(Position::new(*column, *row)),
        _ => None,
    }
}

impl Component for ConfigScreen {
    fn id(&self) -> ComponentId {
        ComponentId::new("config-screen")
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        Panel::new("config")
            .title(" DEVdots Configuration ")
            .render(frame, area, state);
        let layout = sections(area);
        let tab_areas = tabs(layout[0]);
        for (section, &tab) in Section::ALL.iter().zip(tab_areas.iter()) {
            let style = if *section == self.section {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray).bg(Color::DarkGray)
            };
            frame.render_widget(Paragraph::new(section.label()).centered().style(style), tab);
        }
        for (label, &button) in ["Undo (Ctrl+Z)", "Save (Ctrl+S)"]
            .iter()
            .zip(actions(layout[0]).iter())
        {
            frame.render_widget(
                Paragraph::new(*label)
                    .centered()
                    .style(Style::default().fg(Color::LightCyan)),
                button,
            );
        }

        let body = layout[1];
        if self.section == Section::Themes {
            let theme_areas = theme_layout(body);
            frame.render_widget(
                Paragraph::new(format!("Theme: {}", self.fields[0].value)),
                theme_areas[0],
            );
            self.themes.render(frame, theme_areas[1], state);
        } else {
            for (index, label, area) in self.field_rows(body) {
                let label_area = Rect {
                    height: area.height.min(1),
                    ..area
                };
                let marker = if index == self.focus { "› " } else { "  " };
                let hint = if choices(index).is_empty() {
                    ""
                } else {
                    "  ‹ / ›"
                };
                frame.render_widget(Paragraph::new(format!("{marker}{label}{hint}")), label_area);
                if area.height > 1 {
                    self.fields[index].render(
                        frame,
                        Rect::new(area.x, area.y + 1, area.width, area.height - 1),
                        state,
                    );
                }
            }
        }
        let hint = if self.section == Section::Themes {
            "F1–F6 Sections   ↑↓ Browse   Enter Select   Esc Close"
        } else {
            "F1–F6 Sections   Tab Next   ←/→ Options   Enter Preview   Esc Close"
        };
        frame.render_widget(
            Paragraph::new(if state.message.is_empty() {
                hint
            } else {
                &state.message
            }),
            layout[2],
        );
        if state.warning.is_some() {
            state.render_notice(frame, layout[3], "");
        }
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        let layout = sections(state.dims);
        let click = clicked(event);
        let tab =
            click.and_then(|point| tabs(layout[0]).iter().position(|area| area.contains(point)));
        let key = match event {
            Event::Key(key) => Some(key),
            _ => None,
        };
        let code = key.map(|key| &key.code);
        state.clear_message();
        let action = click.and_then(|point| {
            actions(layout[0])
                .iter()
                .position(|area| area.contains(point))
        });
        let shortcut =
            |ch| key.is_some_and(|key| key.modifiers.ctrl && key.code == KeyEventCode::Char(ch));
        if code == Some(&KeyEventCode::Esc) {
            self.update_warning(state);
            if state.warning.is_none() || self.confirm_discard {
                let restored =
                    UserConfig::load().and_then(|saved| self.preview.finish(Some(&saved)));
                if let Err(error) = restored {
                    state.warn(format!(
                        "Could not restore preview: {error}. Press Esc again to close."
                    ));
                } else {
                    state.running = false;
                }
            } else {
                self.confirm_discard = true;
                self.update_warning(state);
            }
            return EventOutcome::Consumed;
        }
        self.confirm_discard = false;
        if action == Some(1) || shortcut('s') {
            return self.save_with_feedback(state);
        }
        if action == Some(0) || shortcut('z') {
            if let Some((index, value)) = self.history.pop() {
                self.set_value(index, value);
                self.preview_field(index, state);
                if index == 0 {
                    self.themes.selected = THEMES
                        .iter()
                        .position(|theme| *theme == self.fields[0].value)
                        .unwrap_or(0);
                }
                if let Some(section) = Section::ALL
                    .into_iter()
                    .find(|section| section.fields().iter().any(|(field, _)| *field == index))
                {
                    self.switch_section(section);
                    self.focus(index);
                }
            }
            self.update_warning(state);
            return EventOutcome::Consumed;
        }
        let section = match code {
            Some(KeyEventCode::F(number @ 1..=6)) => Some(usize::from(*number - 1)),
            _ => tab,
        };
        if let Some(section) = section.and_then(|index| Section::ALL.get(index)) {
            self.switch_section(*section);
            self.update_warning(state);
            return EventOutcome::Consumed;
        }

        let body = layout[1];
        if self.section == Section::Themes {
            let list = theme_layout(body)[1].inner(ratatui::layout::Margin::new(1, 1));
            let offset = self
                .themes
                .selected
                .saturating_sub(usize::from(list.height.saturating_sub(1)));
            if let Some(point) = click {
                if !list.contains(point) {
                    return EventOutcome::Ignored;
                }
                let index = offset + usize::from(point.y - list.y);
                if index >= THEMES.len() {
                    return EventOutcome::Ignored;
                }
                self.themes.selected = index;
            } else if code != Some(&KeyEventCode::Enter) {
                if matches!(event, Event::Mouse(MouseCodeEvent::Press { .. })) {
                    return EventOutcome::Ignored;
                }
                return self.themes.handle_event(event, state);
            }
            if let Some(theme) = self.themes.selected_item() {
                let theme = theme.to_string();
                if self.fields[0].value != theme {
                    self.history.push((0, self.fields[0].value.clone()));
                    self.set_value(0, theme.clone());
                }
                state.set_message(format!("Selected {theme}. Ctrl+S to save."));
            }
        } else if let Some(point) = click {
            let target = self
                .field_rows(body)
                .find(|(_, _, area)| area.contains(point))
                .map(|(index, _, _)| index);
            let Some(index) = target else {
                return EventOutcome::Ignored;
            };
            self.focus(index);
        } else if matches!(code, Some(KeyEventCode::Tab | KeyEventCode::BackTab)) {
            let fields = self.section.fields();
            let position = fields
                .iter()
                .position(|&(index, _)| index == self.focus)
                .unwrap_or(0);
            let step = if code == Some(&KeyEventCode::BackTab) {
                fields.len() - 1
            } else {
                1
            };
            self.focus(fields[(position + step) % fields.len()].0);
        } else if code == Some(&KeyEventCode::Enter) {
            self.preview_field(self.focus, state);
        } else {
            let index = self.focus;
            let previous = self.fields[index].value.clone();
            let options = choices(index);
            let outcome = if !options.is_empty()
                && matches!(code, Some(KeyEventCode::Left | KeyEventCode::Right))
            {
                let current = options
                    .iter()
                    .position(|option| *option == previous)
                    .unwrap_or(0);
                let step = if code == Some(&KeyEventCode::Left) {
                    options.len() - 1
                } else {
                    1
                };
                self.set_value(index, options[(current + step) % options.len()].into());
                self.preview_field(index, state);
                EventOutcome::Consumed
            } else if options.is_empty() {
                self.fields[index].handle_event(event, state)
            } else {
                EventOutcome::Ignored
            };
            if previous != self.fields[index].value {
                self.history.push((index, previous));
            }
            self.update_warning(state);
            return outcome;
        }
        self.update_warning(state);
        EventOutcome::Consumed
    }

    fn wants_focus(&self) -> bool {
        true
    }
}

fn run_cli(args: &[String]) -> io::Result<()> {
    match args {
        [help] if matches!(help.as_str(), "-h" | "--help") => {
            println!("Usage: config-screen [list | get KEY | set KEY VALUE [KEY VALUE ...] | themes | theme NAME | apply-wallpaper]");
            println!("Keys: {}", KEYS.join(", "));
        }
        [command] if command == "list" => {
            for (key, value) in KEYS.iter().zip(UserConfig::load()?.values()) {
                println!("{key}: {value}");
            }
        }
        [command, key] if command == "get" => {
            println!("{}", UserConfig::load()?.values()[key_index(key)?]);
        }
        [command, pairs @ ..] if command == "set" && pairs.len() >= 2 && pairs.len() % 2 == 0 => {
            let changes = pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| Ok((key_index(&pair[0])?, pair[1].clone())))
                .collect::<io::Result<Vec<_>>>()?;
            save_changes(changes)?;
        }
        [command] if command == "apply-wallpaper" => apply_wallpaper(&UserConfig::load()?)?,
        [command] if command == "themes" => {
            println!("{}", THEMES.join("\n"));
        }
        [command, theme] if command == "theme" && THEMES.contains(&theme.as_str()) => {
            save_changes([(0, theme.clone())])?;
        }
        [command, theme] if command == "theme" => {
            return Err(invalid(format!("unknown theme '{theme}'")))
        }
        _ => return Err(invalid("invalid arguments. Run config-screen --help")),
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        return run_cli(&args);
    }
    let mut app = App::new()?;
    app.add_component(Box::new(ConfigScreen::new()?));
    app.run()
}
