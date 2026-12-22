use quickshelf::{
    components::Input,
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
use std::{
    collections::BTreeSet,
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

struct Entry {
    name: String,
    path: PathBuf,
}

fn desktop_files(
    root: &Path,
    directory: &Path,
    seen: &mut BTreeSet<String>,
    apps: &mut Vec<Entry>,
) {
    let Ok(children) = fs::read_dir(directory) else {
        return;
    };
    let mut children: Vec<_> = children.flatten().collect();
    children.sort_by_key(|entry| entry.file_name());
    for child in children {
        let path = child.path();
        if child.file_type().is_ok_and(|kind| kind.is_dir()) {
            desktop_files(root, &path, seen, apps);
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
            continue;
        }
        let id = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('/', "-");
        if !seen.insert(id) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let mut fields = text
            .lines()
            .skip_while(|line| line.trim() != "[Desktop Entry]")
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .filter_map(|line| line.split_once('='))
            .collect::<std::collections::BTreeMap<_, _>>();
        if fields.remove("Type") != Some("Application")
            || fields.get("Hidden") == Some(&"true")
            || fields.get("NoDisplay") == Some(&"true")
        {
            continue;
        }
        if let Some(name) = fields.get("Name") {
            apps.push(Entry {
                name: name.chars().filter(|ch| !ch.is_control()).collect(),
                path,
            });
        }
    }
}

fn rows(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .margin(1)
    .split(area)
}

struct Launcher {
    query: Input,
    apps: Vec<Entry>,
    matches: Vec<usize>,
    selected: usize,
}

impl Launcher {
    fn filter(&mut self) {
        let query = self.query.value.to_lowercase();
        self.matches = self
            .apps
            .iter()
            .enumerate()
            .filter_map(|(index, app)| {
                query
                    .split_whitespace()
                    .all(|word| app.name.to_lowercase().contains(word))
                    .then_some(index)
            })
            .collect();
        self.selected = 0;
    }

    fn start(&self, area: Rect) -> usize {
        self.selected
            .saturating_add(1)
            .saturating_sub(area.height.into())
    }

    fn launch(&self, state: &mut AppState) {
        let Some(app) = self
            .matches
            .get(self.selected)
            .map(|index| &self.apps[*index])
        else {
            return;
        };
        match Command::new("gio")
            .arg("launch")
            .arg(&app.path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            Ok(status) if status.success() => state.running = false,
            Ok(status) => state.set_message(format!("Could not launch {} ({status})", app.name)),
            Err(error) => state.set_message(error.to_string()),
        }
    }
}

impl Component for Launcher {
    fn id(&self) -> ComponentId {
        ComponentId::new("apps")
    }
    fn wants_focus(&self) -> bool {
        true
    }
    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        frame.render_widget(
            Block::default()
                .title(" Applications ")
                .borders(Borders::ALL),
            area,
        );
        let rows = rows(area);
        self.query.render(frame, rows[0], state);
        if self.matches.is_empty() {
            frame.render_widget(Paragraph::new("No matching applications"), rows[1]);
        }
        for (row, index) in self
            .matches
            .iter()
            .skip(self.start(rows[1]))
            .take(rows[1].height.into())
            .enumerate()
        {
            let selected = row + self.start(rows[1]) == self.selected;
            let style = if selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            frame.render_widget(
                Paragraph::new(self.apps[*index].name.as_str()).style(style),
                Rect {
                    y: rows[1].y + row as u16,
                    height: 1,
                    ..rows[1]
                },
            );
        }
        state.render_notice(
            frame,
            rows[2],
            "Type to search · ↑/↓ Select · Enter or click Open · Esc Close",
        );
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        match event {
            Event::Key(key) if key.code == KeyEventCode::Esc => state.running = false,
            Event::Key(key) if key.code == KeyEventCode::Enter => self.launch(state),
            Event::Key(key) if key.code == KeyEventCode::Up => {
                self.selected = self.selected.saturating_sub(1)
            }
            Event::Key(key) if key.code == KeyEventCode::Down => {
                self.selected = (self.selected + 1).min(self.matches.len().saturating_sub(1))
            }
            Event::Mouse(MouseCodeEvent::WheelUp { .. }) => {
                self.selected = self.selected.saturating_sub(1)
            }
            Event::Mouse(MouseCodeEvent::WheelDown { .. }) => {
                self.selected = (self.selected + 1).min(self.matches.len().saturating_sub(1))
            }
            Event::Mouse(MouseCodeEvent::Press {
                button: MouseButton::Left,
                column,
                row,
            }) => {
                let area = rows(state.dims)[1];
                if area.contains(Position::new(*column, *row)) {
                    let index = self.start(area) + usize::from(*row - area.y);
                    if index < self.matches.len() {
                        self.selected = index;
                        self.launch(state);
                    }
                }
            }
            _ => {
                let outcome = self.query.handle_event(event, state);
                if outcome == EventOutcome::Consumed {
                    self.filter();
                }
                return outcome;
            }
        }
        EventOutcome::Consumed
    }
}

pub fn run() -> io::Result<()> {
    let system =
        env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut apps = Vec::new();
    let mut seen = BTreeSet::new();
    for dir in dirs::data_dir()
        .into_iter()
        .chain(env::split_paths(&system))
    {
        let root = dir.join("applications");
        desktop_files(&root, &root, &mut seen, &mut apps);
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    let mut launcher = Launcher {
        query: Input::new("search").placeholder("Search applications"),
        apps,
        matches: Vec::new(),
        selected: 0,
    };
    launcher.query.focused = true;
    launcher.filter();
    let mut runtime = App::new()?;
    runtime.add_component(Box::new(launcher));
    runtime.run()
}
