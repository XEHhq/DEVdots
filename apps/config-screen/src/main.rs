//! DEVdots configuration screen and its headless command interface.

use quickshelf::{
    components::{Input, Panel},
    event::{KeyEventCode, MouseButton, MouseCodeEvent},
    state::AppState,
    App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use std::io;
mod app_picker;
mod bindings;
mod notifications;
mod settings;
mod system;
use app_picker::{Outcome as PickerOutcome, Picker, Role};
use settings::{
    apply_wallpaper, choices, invalid, save_changes, set_system_browser, set_system_file_manager,
    validate, Preview, UserConfig,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Gui,
    Defaults,
    Wallpaper,
    Animations,
    Keybinds,
}

impl Section {
    const ALL: [Self; 5] = [
        Self::Gui,
        Self::Defaults,
        Self::Wallpaper,
        Self::Animations,
        Self::Keybinds,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Gui => "GUI",
            Self::Defaults => "Defaults",
            Self::Wallpaper => "Wallpaper",
            Self::Animations => "Animations",
            Self::Keybinds => "Keybinds",
        }
    }

    fn fields(self) -> &'static [(usize, &'static str)] {
        match self {
            Self::Gui => &[
                (0, "Font preference"),
                (22, "Active opacity"),
                (23, "Inactive opacity"),
                (24, "Keyboard layout"),
                (25, "Natural scrolling"),
                (26, "Battery indicator"),
                (27, "Notification popup corner"),
                (28, "Launcher window mode"),
                (29, "Show launch progress"),
                (30, "Launch progress style"),
                (TRASH_DAYS, "Clipboard trash days (0 keeps forever)"),
                (PAGE_LIMIT, "Apps per launcher page"),
            ],
            Self::Defaults => &[
                (1, "Terminal"),
                (2, "Editor"),
                (4, "Default browser"),
                (5, "File manager"),
            ],
            Self::Wallpaper => &[
                (3, "Wallpaper path"),
                (6, "Fit mode"),
                (7, "Transition"),
                (8, "Duration in seconds"),
                (21, "Transition origin"),
            ],
            Self::Animations => &[
                (9, "Animations enabled"),
                (10, "Speed"),
                (11, "Window style"),
                (12, "Workspace style"),
                (18, "Animate windows"),
                (19, "Animate borders"),
                (20, "Animate workspaces"),
            ],
            Self::Keybinds => &[],
        }
    }
}

const PAGE_LIMIT: usize = 31;
const TRASH_DAYS: usize = 32;

fn numeric_input(index: usize) -> bool {
    matches!(index, PAGE_LIMIT | TRASH_DAYS)
}

struct ConfigScreen {
    original: UserConfig,
    section: Section,
    fields: Vec<Input>,
    focus: usize,
    editing: bool,
    capturing: bool,
    replace_number: bool,
    history: Vec<(usize, String)>,
    preview: Preview,
    confirm_discard: bool,
    picker: Option<Picker>,
    catalog: Vec<devdots_desktop_apps::DesktopApp>,
}

impl ConfigScreen {
    fn new() -> io::Result<Self> {
        let original = UserConfig::load()?;
        let fields: Vec<_> = original
            .keys()
            .iter()
            .zip(original.values())
            .map(|(&key, value)| {
                let mut field = Input::new(key).placeholder("value");
                field.value = value.into();
                field.cursor = value.len();
                field
            })
            .collect();
        Ok(Self {
            original,
            section: Section::Gui,
            fields,
            focus: 0,
            editing: false,
            capturing: false,
            replace_number: false,
            history: Vec::new(),
            preview: Preview::default(),
            confirm_discard: false,
            picker: None,
            catalog: devdots_desktop_apps::installed(&devdots_desktop_apps::data_roots()),
        })
    }

    fn focus(&mut self, index: usize) {
        self.fields[self.focus].focused = false;
        self.focus = index;
        self.replace_number = self.editing && numeric_input(index);
        self.fields[index].focused = self.editing;
    }

    fn set_editing(&mut self, enabled: bool) {
        self.editing = enabled;
        self.replace_number = enabled && numeric_input(self.focus);
        self.capturing = false;
        self.fields[self.focus].focused = enabled;
    }

    fn edit_field(&mut self) {
        if let Some(role) = Role::for_field(self.focus) {
            self.set_editing(false);
            self.picker = Some(Picker::new(
                self.focus,
                role,
                &self.fields[self.focus].value,
                &self.catalog,
            ));
        } else {
            self.set_editing(true);
        }
    }

    fn fields_for(&self, section: Section) -> Vec<(usize, &str)> {
        if section == Section::Keybinds {
            let keys = self.original.keys();
            return self
                .original
                .bindings
                .iter()
                .filter_map(|binding| {
                    let index = keys.iter().position(|key| *key == binding.key)?;
                    Some((index, binding.label.as_str()))
                })
                .collect();
        }
        section.fields().to_vec()
    }

    fn switch_section(&mut self, section: Section) {
        self.set_editing(false);
        self.section = section;
        if let Some((index, _)) = self.fields_for(section).first().copied() {
            self.focus(index);
        }
    }

    fn move_field(&mut self, backwards: bool) {
        let fields = self.fields_for(self.section);
        if fields.is_empty() {
            return;
        }
        let position = fields
            .iter()
            .position(|&(index, _)| index == self.focus)
            .unwrap_or(0);
        let step = if backwards { fields.len() - 1 } else { 1 };
        let index = fields[(position + step) % fields.len()].0;
        self.focus(index);
    }

    fn field_rows(&self, body: Rect) -> impl Iterator<Item = (usize, &str, Rect)> {
        let fields = self.fields_for(self.section);
        let focused = fields
            .iter()
            .position(|&(index, _)| index == self.focus)
            .unwrap_or(0);
        let count = usize::from((body.height / 4).max(1));
        let start = focused.saturating_sub(count - 1);
        fields
            .into_iter()
            .skip(start)
            .take(count)
            .enumerate()
            .map(move |(row, (index, label))| {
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
        for (index, (value, previous)) in self.fields.iter().zip(self.original.values()).enumerate()
        {
            if value.value != previous && validate(index, &value.value).is_ok() {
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
        let browser = changes.iter().any(|(index, _)| *index == 4);
        let files = changes.iter().any(|(index, _)| *index == 5);
        let wallpaper_path = changes.iter().any(|(index, _)| *index == 3);
        let wallpaper = changes
            .iter()
            .any(|(index, _)| matches!(index, 3 | 6..=8 | 21));
        let hypr = changes
            .iter()
            .any(|(index, _)| matches!(index, 1 | 4 | 5 | 9..=20 | 22..=27 | 32..));
        let keys = self.original.keys();
        self.original = save_changes(
            changes
                .into_iter()
                .map(|(index, value)| (keys[index].to_owned(), value)),
        )?;
        self.history.clear();
        self.confirm_discard = false;
        let values = self
            .original
            .values()
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        self.fields = self
            .original
            .keys()
            .into_iter()
            .map(|key| Input::new(key).placeholder("value"))
            .collect();
        self.focus = self.focus.min(self.fields.len() - 1);
        self.fields[self.focus].focused = self.editing;
        for (index, value) in values.into_iter().enumerate() {
            self.set_value(index, value);
        }
        let apply = (|| {
            self.preview.finish(None)?;
            if hypr && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
                settings::desktop_command("hyprctl", &["reload"])?;
            }
            if wallpaper {
                let path = self.original.values()[3];
                let selector =
                    dirs::config_dir().map(|dir| dir.join("matugen/wallpaper-select.sh"));
                if let Some(selector) = selector
                    .as_deref()
                    .and_then(std::path::Path::to_str)
                    .filter(|selector| {
                        wallpaper_path
                            && !path.is_empty()
                            && std::path::Path::new(selector).is_file()
                            && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
                    })
                {
                    settings::desktop_command("bash", &[selector, path])?;
                } else {
                    apply_wallpaper(&self.original)?;
                }
            }
            if browser {
                set_system_browser(self.original.values()[4])?;
            }
            if files {
                set_system_file_manager(self.original.values()[5])?;
            }
            Ok::<_, io::Error>(())
        })();
        apply
            .map_err(|error| io::Error::other(format!("Saved, but desktop update failed: {error}")))
    }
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

fn tabs(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::horizontal([Constraint::Ratio(1, 5); 5]).split(Rect {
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
        if let Some(picker) = &self.picker {
            picker.render(frame, area);
            return;
        }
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
            frame.render_widget(
                Paragraph::new(if *section == self.section {
                    format!("[ {} ]", section.label())
                } else {
                    section.label().into()
                })
                .centered()
                .style(style),
                tab,
            );
        }
        for (label, &button) in ["[ Undo (Ctrl+Z) ]", "[ Save (Ctrl+S) ]"]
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

        let header = Rect {
            y: layout[0].y + 2,
            height: layout[0].height.saturating_sub(2),
            ..layout[0]
        };
        frame.render_widget(
            Block::default()
                .borders(Borders::BOTTOM)
                .title(format!(" ▰  {} settings ", self.section.label()))
                .title_style(Style::default().add_modifier(Modifier::BOLD)),
            header,
        );
        let body = layout[1];
        for (index, label, area) in self.field_rows(body) {
            let label_area = Rect {
                height: area.height.min(1),
                ..area
            };
            let marker = if index == self.focus {
                if self.editing {
                    "» "
                } else {
                    "› "
                }
            } else {
                "· "
            };
            let choice_hint = if Role::for_field(index).is_some() {
                "   [ Choose app › ]"
            } else if index == PAGE_LIMIT {
                "  (1–24)"
            } else if choices(index).is_empty() {
                ""
            } else {
                "  ‹ / ›"
            };
            let label_style = if index == self.focus {
                Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
            } else {
                Style::default()
            };
            frame.render_widget(
                Paragraph::new(format!(" {marker}{label}{choice_hint}")).style(label_style),
                label_area,
            );
            if area.height > 1 {
                let field_area = Rect::new(
                    area.x + 2,
                    area.y + 1,
                    area.width.saturating_sub(4),
                    area.height - 1,
                );
                if self.editing && index == self.focus {
                    self.fields[index].render(frame, field_area, state);
                } else {
                    let value = self.fields[index].value();
                    let value = if value.is_empty() {
                        "Unset"
                    } else {
                        self.catalog
                            .iter()
                            .find(|app| app.id == value)
                            .map_or(value, |app| app.name.as_str())
                    };
                    frame.render_widget(Paragraph::new(format!("  {value}")), field_area);
                }
            }
        }
        let hint = if self.capturing {
            "Press the new shortcut   Esc Cancel"
        } else if self.editing && self.section == Section::Keybinds {
            "↑/↓ Shortcuts   Enter Capture   Type to edit manually   Esc Back"
        } else if self.editing {
            "↑/↓ Fields   ←/→ Choices   Enter Preview   Esc Back"
        } else {
            "←/→ Tabs   ↑/↓ Options   Enter Choose or edit   Esc Close"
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
        if let Some(picker) = &mut self.picker {
            match picker.handle(event, state) {
                PickerOutcome::Active => {}
                PickerOutcome::Cancel => self.picker = None,
                PickerOutcome::Select(value) => {
                    self.picker = None;
                    let index = self.focus;
                    let previous = self.fields[index].value.clone();
                    if value != previous {
                        self.history.push((index, previous));
                        self.set_value(index, value);
                        self.preview_field(index, state);
                    }
                    self.update_warning(state);
                }
            }
            return EventOutcome::Consumed;
        }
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
        if self.capturing {
            if let Some(key) = key {
                if key.code == KeyEventCode::Esc && key.modifiers == Default::default() {
                    self.capturing = false;
                } else if let Some(chord) = bindings::captured_chord(key) {
                    self.capturing = false;
                    let index = self.focus;
                    let previous = self.fields[index].value.clone();
                    if previous != chord {
                        self.history.push((index, previous));
                        self.set_value(index, chord);
                        self.preview_field(index, state);
                    }
                    self.update_warning(state);
                } else {
                    state.set_message(
                        "This key was not recognized. Try another chord or press Esc.",
                    );
                }
            }
            return EventOutcome::Consumed;
        }
        let action = click.and_then(|point| {
            actions(layout[0])
                .iter()
                .position(|area| area.contains(point))
        });
        let shortcut =
            |ch| key.is_some_and(|key| key.modifiers.ctrl && key.code == KeyEventCode::Char(ch));
        if code == Some(&KeyEventCode::Esc) {
            if self.editing {
                self.set_editing(false);
                self.update_warning(state);
                return EventOutcome::Consumed;
            }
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
                if let Some(section) = Section::ALL.into_iter().find(|section| {
                    self.fields_for(*section)
                        .iter()
                        .any(|(field, _)| *field == index)
                }) {
                    self.switch_section(section);
                    self.focus(index);
                }
            }
            self.update_warning(state);
            return EventOutcome::Consumed;
        }
        let section = match code {
            Some(KeyEventCode::F(number @ 1..=5)) => Some(usize::from(*number - 1)),
            _ => tab,
        };
        if let Some(section) = section.and_then(|index| Section::ALL.get(index)) {
            self.switch_section(*section);
            self.update_warning(state);
            return EventOutcome::Consumed;
        }

        let body = layout[1];
        if let Some(point) = click {
            let target = self
                .field_rows(body)
                .find(|(_, _, area)| area.contains(point))
                .map(|(index, _, _)| index);
            let Some(index) = target else {
                return EventOutcome::Ignored;
            };
            self.focus(index);
            self.edit_field();
        } else if matches!(
            code,
            Some(KeyEventCode::Up | KeyEventCode::Down | KeyEventCode::Tab | KeyEventCode::BackTab)
        ) {
            self.move_field(matches!(
                code,
                Some(KeyEventCode::Up | KeyEventCode::BackTab)
            ));
        } else if code == Some(&KeyEventCode::Enter) {
            if self.editing && self.section == Section::Keybinds {
                self.capturing = true;
            } else if self.editing {
                self.preview_field(self.focus, state);
            } else if !self.fields_for(self.section).is_empty() {
                self.edit_field();
            }
        } else if !self.editing
            && self.section == Section::Keybinds
            && code == Some(&KeyEventCode::Char(' '))
            && !self.fields_for(self.section).is_empty()
        {
            self.set_editing(true);
            self.capturing = true;
        } else if !self.editing {
            if matches!(code, Some(KeyEventCode::Left | KeyEventCode::Right)) {
                let at = Section::ALL
                    .iter()
                    .position(|section| *section == self.section)
                    .unwrap();
                let step = if code == Some(&KeyEventCode::Left) {
                    Section::ALL.len() - 1
                } else {
                    1
                };
                self.switch_section(Section::ALL[(at + step) % Section::ALL.len()]);
            } else {
                return EventOutcome::Ignored;
            }
        } else {
            let index = self.focus;
            let previous = self.fields[index].value.clone();
            let options = choices(index);
            let outcome = if index == PAGE_LIMIT
                && matches!(code, Some(KeyEventCode::Left | KeyEventCode::Right))
            {
                let count = previous.parse::<i16>().unwrap_or(24);
                let step = if code == Some(&KeyEventCode::Left) {
                    -1
                } else {
                    1
                };
                self.set_value(index, (count + step).clamp(1, 24).to_string());
                self.replace_number = false;
                EventOutcome::Consumed
            } else if numeric_input(index)
                && (matches!(code, Some(KeyEventCode::Char(c)) if c.is_ascii_digit())
                    || matches!(event, Event::Paste(text) if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())))
            {
                if self.replace_number {
                    self.set_value(index, String::new());
                    self.replace_number = false;
                }
                self.fields[index].handle_event(event, state)
            } else if numeric_input(index) && matches!(code, Some(KeyEventCode::Char(_))) {
                EventOutcome::Ignored
            } else if !options.is_empty()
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
        [command, kind] if command == "clipboard-capture" => system::capture(kind)?,
        [command] if command == "clipboard-cleanup" => system::cleanup()?,
        [command] if command == "notification-receive" => notifications::receive()?,
        [command, view] if command == "system" => system::run(view)?,
        [command] if command == "notifications" => notifications::run(None)?,
        [command, id] if command == "notification-popup" => notifications::run(Some(
            id.parse().map_err(|_| invalid("Invalid notification ID"))?,
        ))?,
        [help] if matches!(help.as_str(), "-h" | "--help") => {
            println!("Usage: config-screen [list | get KEY | set KEY VALUE [KEY VALUE ...] | apply-wallpaper]");
            println!("Keys: {}", UserConfig::load()?.keys().join(", "));
        }
        [command] if command == "list" => {
            let config = UserConfig::load()?;
            for (key, value) in config.keys().into_iter().zip(config.values()) {
                println!("{key}: {value}");
            }
        }
        [command, key] if command == "get" => {
            let config = UserConfig::load()?;
            println!("{}", config.values()[config.key_index(key)?]);
        }
        [command, pairs @ ..] if command == "set" && pairs.len() >= 2 && pairs.len() % 2 == 0 => {
            let changes = pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| (pair[0].clone(), pair[1].clone()));
            save_changes(changes)?;
        }
        [command] if command == "apply-wallpaper" => apply_wallpaper(&UserConfig::load()?)?,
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
