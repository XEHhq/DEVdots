use crate::launch_watch::LaunchWatch;
use quickshelf::{
    components::Input,
    event::{KeyEventCode, MouseButton, MouseCodeEvent},
    layout::{MainContent, Margin},
    state::AppState,
    window::{FitAxis, FlexibleWindow},
    App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, Read, Seek},
    ops::Range,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

struct Entry {
    name: String,
    path: PathBuf,
    window_classes: Vec<String>,
    icon: Option<String>,
    thumbnail: OnceLock<Option<image::RgbaImage>>,
}

impl Entry {
    fn thumbnail(&self, data_roots: &[PathBuf]) -> Option<&image::RgbaImage> {
        self.thumbnail
            .get_or_init(|| {
                let name = self.icon.as_deref()?;
                let path = Path::new(name);
                let icon = if path.is_absolute() {
                    path.to_owned()
                } else {
                    if name.is_empty() || name.contains('/') || name == "." || name == ".." {
                        return None;
                    }
                    data_roots.iter().find_map(|root| {
                        ["256x256", "64x64", "48x48", "32x32"]
                            .into_iter()
                            .map(|size| {
                                root.join("icons/hicolor")
                                    .join(size)
                                    .join("apps")
                                    .join(format!("{name}.png"))
                            })
                            .chain([root.join("pixmaps").join(format!("{name}.png"))])
                            .find(|path| path.is_file())
                    })?
                };
                if !icon
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
                    || !icon.is_file()
                {
                    return None;
                }
                let mut reader = image::ImageReader::open(icon).ok()?;
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(1024);
                limits.max_image_height = Some(1024);
                limits.max_alloc = Some(16 * 1024 * 1024);
                reader.limits(limits);
                Some(reader.decode().ok()?.thumbnail_exact(12, 12).to_rgba8())
            })
            .as_ref()
    }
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
        if !seen.insert(id.clone()) {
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
                window_classes: [
                    fields.get("StartupWMClass").copied().unwrap_or_default(),
                    id.trim_end_matches(".desktop"),
                    // Flatpak and other reverse-DNS entries can use the short app ID.
                    id.trim_end_matches(".desktop")
                        .rsplit('.')
                        .next()
                        .unwrap_or_default(),
                ]
                .into_iter()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect(),
                icon: fields.get("Icon").map(|value| value.trim().to_owned()),
                thumbnail: OnceLock::new(),
            });
        }
    }
}

const LAUNCHER_LAYOUT: MainContent = MainContent {
    margin: Margin::new(2, 1),
    padding: Margin::new(2, 1),
    border: 1,
    header_rows: 3,
    footer_rows: 1,
};
const ICON_COLUMN_WIDTH: u16 = 14;
const MAX_PAGE_SIZE: u16 = 24;

fn page_range(total: usize, selected: usize, capacity: usize) -> Range<usize> {
    let selected = selected.min(total.saturating_sub(1));
    let start = selected / capacity * capacity;
    start..(start + capacity).min(total)
}

fn visible_range(page: Range<usize>, selected: usize, height: u16) -> Range<usize> {
    let count = usize::from(height).min(page.len());
    let start = selected
        .saturating_add(1)
        .saturating_sub(count)
        .clamp(page.start, page.end - count);
    start..start + count
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProgressStyle {
    Off,
    Bar,
    Spinner,
}

impl ProgressStyle {
    fn indicator(self, started: Instant, width: u16) -> String {
        let tick = (started.elapsed().as_millis() / 85) as usize;
        match self {
            Self::Off => String::new(),
            Self::Spinner => {
                let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
                frames[tick % frames.len()].into()
            }
            Self::Bar => {
                let cells = usize::from(width / 4).clamp(5, 14);
                let travel = cells - 3;
                let head = travel.abs_diff((tick % (2 * travel)).abs_diff(travel));
                (0..cells)
                    .map(|cell| {
                        if (head..head + 3).contains(&cell) {
                            '▰'
                        } else {
                            '▱'
                        }
                    })
                    .collect()
            }
        }
    }
}

struct Launcher {
    query: Input,
    apps: Vec<Entry>,
    data_roots: Vec<PathBuf>,
    matches: Vec<usize>,
    selected: usize,
    host: Option<FlexibleWindow>,
    launching: Option<JoinHandle<io::Result<()>>>,
    progress: Option<(String, Instant)>,
    progress_style: ProgressStyle,
    page_size: u16,
    check_settings_at: Instant,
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

    fn page_capacity(&self, viewport: Rect) -> usize {
        // A flexible window gets its height from its page. Using the current
        // height to size the page would make a short final page repaginate.
        let rows = if self.host.is_some() {
            self.page_size
        } else {
            self.page_size.min(viewport.height.max(1))
        };
        usize::from(rows)
    }

    fn page(&self, viewport: Rect) -> Range<usize> {
        page_range(
            self.matches.len(),
            self.selected,
            self.page_capacity(viewport),
        )
    }

    fn step_page(&mut self, viewport: Rect, forward: bool) {
        let capacity = self.page_capacity(viewport);
        let start = self.page(viewport).start;
        if forward {
            let next = start + capacity;
            if next < self.matches.len() {
                self.selected = next;
            }
        } else {
            self.selected = start.saturating_sub(capacity);
        }
    }

    fn icon(&self, area: Rect) -> Option<(&image::RgbaImage, u16)> {
        if area.width < 38 || area.height == 0 {
            return None;
        }
        let selected = *self.matches.get(self.selected)?;
        let pixels = self.apps[selected].thumbnail(&self.data_roots)?;
        Some((pixels, area.height.min(6)))
    }

    fn content_area(&self, viewport: Rect) -> Rect {
        Rect {
            height: viewport.height.min(self.page(viewport).len() as u16),
            ..viewport
        }
    }

    fn list_area(content: Rect) -> Rect {
        // Keep the list width stable when an icon appears or a page gets shorter.
        let preview = if content.width >= 38 {
            ICON_COLUMN_WIDTH
        } else {
            0
        };
        Rect {
            width: content.width - preview,
            ..content
        }
    }

    fn launch(&mut self, state: &mut AppState) {
        if self.launching.is_some() {
            return;
        }
        let Some(app) = self
            .matches
            .get(self.selected)
            .map(|index| &self.apps[*index])
        else {
            return;
        };
        state.clear_message();
        let desktop = app.path.clone();
        let classes = app.window_classes.clone();
        let show_progress = self.progress_style != ProgressStyle::Off;
        if show_progress {
            self.progress = Some((app.name.clone(), Instant::now()));
        }
        self.launching = Some(thread::spawn(move || {
            let watch = show_progress.then(LaunchWatch::start).flatten();
            let mut command = Command::new("setsid");
            command.args(["--wait", "gio", "launch"]).arg(&desktop);
            // The window can close as soon as GIO reports that it started the app.
            // Its process must already be outside Kitty's controlling terminal session.
            for key in [
                "KITTY_WINDOW_ID",
                "KITTY_LISTEN_ON",
                "QUICKSHELF_RESIZE_SOCKET",
            ] {
                command.env_remove(key);
            }
            let bin = env::var_os("XDG_BIN_HOME")
                .map(PathBuf::from)
                .or_else(|| dirs::home_dir().map(|home| home.join(".local/bin")));
            if let Some(bin) = bin {
                let path = env::var_os("PATH").unwrap_or_default();
                if let Ok(path) =
                    env::join_paths(std::iter::once(bin).chain(env::split_paths(&path)))
                {
                    command.env("PATH", path);
                }
            }
            let mut diagnostics = tempfile::tempfile()?;
            let mut child = command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::from(diagnostics.try_clone()?))
                .spawn()?;
            // The child starts outside any group led by itself, so setsid
            // creates the new session in-place and its PID is the session ID.
            let session = child.id();
            let status = child.wait()?;
            if status.success() {
                if let Some(watch) = watch {
                    watch.wait(session, &classes);
                }
                return Ok(());
            }
            // An app might inherit stderr. Read the available diagnostic once
            // GIO finishes, without waiting for the launched app to close it.
            diagnostics.rewind()?;
            let mut bytes = [0; 512];
            let count = diagnostics.read(&mut bytes)?;
            let detail: String = String::from_utf8_lossy(&bytes[..count])
                .trim()
                .chars()
                .filter(|ch| !ch.is_control())
                .take(240)
                .collect();
            Err(io::Error::other(if detail.is_empty() {
                status.to_string()
            } else {
                detail
            }))
        }));
    }

    fn launch_result(&mut self, state: &mut AppState) {
        if !self.launching.as_ref().is_some_and(|job| job.is_finished()) {
            return;
        }
        let job = self.launching.take().expect("finished launch");
        self.progress = None;
        match job.join() {
            Ok(Ok(())) => state.running = false,
            Ok(Err(error)) => state.set_message(format!("Could not launch: {error}")),
            Err(_) => state.set_message("Application launch stopped."),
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
        let areas = LAUNCHER_LAYOUT.split(area);
        frame.render_widget(
            Block::default()
                .title(" Applications ")
                .borders(Borders::ALL),
            areas.frame,
        );
        self.query.render(frame, areas.header, state);
        let page = self.page(areas.main_content);
        let content = self.content_area(areas.main_content);
        let list = Self::list_area(content);
        let visible = visible_range(page.clone(), self.selected, list.height);
        if let Some((pixels, height)) = self.icon(content) {
            let width = height * 2;
            let sample = |x, y| {
                let [r, g, b, a] = pixels
                    .get_pixel(u32::from(x * 12 / width), u32::from(y * 12 / width))
                    .0;
                let blend =
                    |v| ((u16::from(v) * u16::from(a) + 30 * (255 - u16::from(a))) / 255) as u8;
                Color::Rgb(blend(r), blend(g), blend(b))
            };
            let icon = (0..height)
                .map(|y| {
                    Line::from(
                        (0..width)
                            .map(|x| {
                                Span::styled(
                                    "▀",
                                    Style::default()
                                        .fg(sample(x, y * 2))
                                        .bg(sample(x, y * 2 + 1)),
                                )
                            })
                            .collect::<Vec<_>>(),
                    )
                })
                .collect::<Vec<_>>();
            frame.render_widget(
                Paragraph::new(icon),
                Rect {
                    x: content.right() - width,
                    width,
                    height,
                    ..content
                },
            );
        }
        if self.matches.is_empty() {
            frame.render_widget(
                Paragraph::new("No matching applications"),
                areas.main_content,
            );
        }
        for (row, position) in visible.clone().enumerate() {
            let index = self.matches[position];
            let selected = position == self.selected;
            let style = if selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            frame.render_widget(
                Paragraph::new(self.apps[index].name.as_str()).style(style),
                Rect {
                    y: list.y + row as u16,
                    height: 1,
                    ..list
                },
            );
        }
        if let Some((name, start)) = &self.progress {
            let indicator = self.progress_style.indicator(*start, areas.footer.width);
            frame.render_widget(
                Paragraph::new(format!("{indicator}  Opening {name}…"))
                    .style(Style::default().fg(Color::LightCyan)),
                areas.footer,
            );
        } else {
            let capacity = self.page_capacity(areas.main_content);
            let pages = self.matches.len().div_ceil(capacity);
            let hint = if visible.len() < page.len() {
                format!(
                    "Page {}/{pages} · ↑/↓ Scroll · PgUp/PgDn · Enter Open",
                    page.start / capacity + 1
                )
            } else if pages > 1 {
                format!(
                    "Page {}/{pages} · PgUp/PgDn · Enter Open · Esc Close",
                    page.start / capacity + 1
                )
            } else if !self.query.value.is_empty() {
                format!(
                    "{} matches · ↑/↓ Select · Enter Open · Esc Close",
                    self.matches.len()
                )
            } else {
                "Type to search · ↑/↓ Select · Enter or click Open · Esc Close".into()
            };
            state.render_notice(frame, areas.footer, &hint);
        }
    }

    fn after_render(&mut self, area: Rect, state: &mut AppState) {
        self.launch_result(state);
        let now = Instant::now();
        if now >= self.check_settings_at {
            self.page_size = launcher_settings().1;
            self.check_settings_at = now + Duration::from_millis(250);
        }
        // Measure the page before clipping it to the current viewport. Even
        // an empty page needs one row for its message.
        let count = self.page(LAUNCHER_LAYOUT.split(area).main_content).len() as u16;
        if let Some(host) = &mut self.host {
            host.fit_main_content(
                (0, count),
                LAUNCHER_LAYOUT,
                FitAxis::Fixed,
                FitAxis::Content {
                    min: 1,
                    max: MAX_PAGE_SIZE,
                },
            );
        }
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
            Event::Key(key) if key.code == KeyEventCode::PageUp => {
                self.step_page(LAUNCHER_LAYOUT.split(state.dims).main_content, false)
            }
            Event::Key(key) if key.code == KeyEventCode::PageDown => {
                self.step_page(LAUNCHER_LAYOUT.split(state.dims).main_content, true)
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
                let viewport = LAUNCHER_LAYOUT.split(state.dims).main_content;
                let area = Self::list_area(self.content_area(viewport));
                if area.contains(Position::new(*column, *row)) {
                    let visible = visible_range(self.page(viewport), self.selected, area.height);
                    let index = visible.start + usize::from(*row - area.y);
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

fn launcher_settings() -> (ProgressStyle, u16) {
    let config = dirs::config_dir()
        .and_then(|dir| fs::read_to_string(dir.join("devdots/settings.env")).ok())
        .unwrap_or_default();
    let value = |key: &str| {
        config
            .lines()
            .rev()
            .filter_map(|line| line.split_once('='))
            .find_map(|(name, value)| (name == key).then_some(value))
    };
    let progress_style = match (
        value("DEVDOTS_LAUNCHER_PROGRESS"),
        value("DEVDOTS_LAUNCHER_PROGRESS_STYLE"),
    ) {
        (Some("0"), _) => ProgressStyle::Off,
        (_, Some("spinner")) => ProgressStyle::Spinner,
        _ => ProgressStyle::Bar,
    };
    let page_size = value("DEVDOTS_LAUNCHER_APPS_PER_PAGE")
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|value| (1..=MAX_PAGE_SIZE).contains(value))
        .unwrap_or(MAX_PAGE_SIZE);
    (progress_style, page_size)
}

pub fn run() -> io::Result<()> {
    let system =
        env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut apps = Vec::new();
    let mut seen = BTreeSet::new();
    let data_roots = dirs::data_dir()
        .into_iter()
        .chain(env::split_paths(&system))
        .collect::<Vec<_>>();
    for dir in &data_roots {
        let root = dir.join("applications");
        desktop_files(&root, &root, &mut seen, &mut apps);
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    let (progress_style, page_size) = launcher_settings();
    let mut launcher = Launcher {
        query: Input::new("search").placeholder("Search applications"),
        apps,
        data_roots,
        matches: Vec::new(),
        selected: 0,
        host: FlexibleWindow::from_env(),
        launching: None,
        progress: None,
        progress_style,
        page_size,
        check_settings_at: Instant::now(),
    };
    launcher.query.focused = true;
    launcher.filter();
    let mut runtime = App::new()?;
    runtime.add_component(Box::new(launcher));
    runtime.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};

    #[test]
    fn launcher_keeps_clear_space_around_its_frame_and_content() {
        let launcher = Launcher {
            query: Input::new("search").placeholder("Search applications"),
            apps: Vec::new(),
            data_roots: Vec::new(),
            matches: Vec::new(),
            selected: 0,
            host: None,
            launching: None,
            progress: None,
            progress_style: ProgressStyle::Off,
            page_size: MAX_PAGE_SIZE,
            check_settings_at: Instant::now(),
        };
        let state = AppState::new();
        for height in [11, 34] {
            let mut terminal = Terminal::new(TestBackend::new(76, height)).unwrap();
            terminal
                .draw(|frame| launcher.render(frame, frame.size(), &state))
                .unwrap();
            let buffer = terminal.backend().buffer();
            for y in 0..height {
                for x in [0, 1, 74, 75] {
                    assert_eq!(buffer.get(x, y).symbol(), " ");
                }
            }
            for x in 0..76 {
                for y in [0, height - 1] {
                    assert_eq!(buffer.get(x, y).symbol(), " ");
                }
            }
            assert_eq!(buffer.get(2, 1).symbol(), "┌");
            assert_eq!(buffer.get(73, height - 2).symbol(), "┘");
            assert_eq!(buffer.get(5, 3).symbol(), "┌");
            assert_eq!(buffer.get(5, 6).symbol(), "N");
        }
    }
}
