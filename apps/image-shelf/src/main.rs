//! DEVdots Image Shelf and its headless command interface.

mod launch_watch;
mod launcher;

use devdots_desktop_panes::{action_label, pane};
use quickshelf::{
    components::List,
    event::{KeyEventCode, MouseButton, MouseCodeEvent},
    image::ImageItem,
    state::AppState,
    storage, App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    widgets::{List as RatList, ListItem, ListState, Paragraph},
    Frame,
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Shelf {
    images: Vec<PathBuf>,
    hidden: Vec<PathBuf>,
    selected: Option<PathBuf>,
}

impl Shelf {
    fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("devdots/shelf-images.toml")
    }

    fn load() -> io::Result<Self> {
        let mut shelf: Self = storage::load(&Self::path())?;
        shelf.merge_directory()?;
        Ok(shelf)
    }

    fn update(change: impl FnOnce(&mut Shelf) -> io::Result<()>) -> io::Result<Self> {
        storage::update(&Self::path(), |shelf: &mut Self| {
            shelf.merge_directory()?;
            change(shelf)?;
            shelf.normalize_selection();
            Ok(Self {
                images: shelf.images.clone(),
                hidden: shelf.hidden.clone(),
                selected: shelf.selected.clone(),
            })
        })
    }

    fn merge_directory(&mut self) -> io::Result<()> {
        let previous = std::mem::take(&mut self.images);
        for path in previous {
            let path = path.canonicalize().unwrap_or(path);
            if !self.images.contains(&path) {
                self.images.push(path);
            }
        }

        let directory = std::env::var_os("DEVDOTS_IMAGE_DIR")
            .map(PathBuf::from)
            .or_else(dirs::picture_dir);
        if let Some(directory) = directory {
            let entries = match fs::read_dir(directory) {
                Ok(entries) => Some(entries),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error),
            };
            if let Some(entries) = entries {
                let mut scanned = Vec::new();
                for entry in entries {
                    let path = entry?.path();
                    if path.is_file() || path.is_dir() {
                        match path.canonicalize() {
                            Ok(path) if path.to_str().is_some() => scanned.push(path),
                            Ok(_) => {}
                            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                            Err(error) => return Err(error),
                        }
                    }
                }
                scanned.sort();
                for path in scanned {
                    if !self.hidden.contains(&path) && !self.images.contains(&path) {
                        self.images.push(path);
                    }
                }
            }
        }
        self.normalize_selection();
        Ok(())
    }

    fn normalize_selection(&mut self) {
        if !self
            .selected
            .as_ref()
            .is_some_and(|path| self.images.contains(path))
        {
            self.selected = self.images.first().cloned();
        }
    }

    fn add(&mut self, path: &Path) -> io::Result<()> {
        let path = path.canonicalize()?;
        if !(path.is_file() || path.is_dir()) {
            return Err(invalid(format!(
                "expected a regular file or folder: {}",
                path.display()
            )));
        }
        if path.to_str().is_none() {
            return Err(invalid("shelf paths must be valid UTF-8"));
        }
        self.hidden.retain(|hidden| hidden != &path);
        if !self.images.contains(&path) {
            self.images.push(path);
        }
        Ok(())
    }

    fn position(&self, path: &Path) -> io::Result<usize> {
        self.images
            .iter()
            .position(|candidate| candidate == path)
            .ok_or_else(|| {
                invalid(format!(
                    "item is no longer on the shelf: {}",
                    path.display()
                ))
            })
    }

    fn select(&mut self, path: &Path) -> io::Result<()> {
        self.position(path)?;
        self.selected = Some(path.to_owned());
        Ok(())
    }

    fn remove(&mut self, path: &Path) -> io::Result<()> {
        let index = self.position(path)?;
        let removed = self.images.remove(index);
        if !self.hidden.contains(&removed) {
            self.hidden.push(removed);
        }
        if self.selected.as_deref() == Some(path) {
            self.selected = self
                .images
                .get(index)
                .or_else(|| self.images.last())
                .cloned();
        }
        Ok(())
    }

    fn move_item(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        let from = self.position(from)?;
        let to = self.position(to)?;
        let item = self.images.remove(from);
        self.images.insert(to, item);
        Ok(())
    }

    fn item(&self, index: Option<&str>) -> io::Result<&Path> {
        match index {
            Some(index) => {
                let index = index
                    .parse::<usize>()
                    .map_err(|_| invalid("expected a zero-based index"))?;
                self.images
                    .get(index)
                    .map(PathBuf::as_path)
                    .ok_or_else(|| invalid(format!("image index {index} out of range")))
            }
            None => self
                .selected
                .as_deref()
                .ok_or_else(|| invalid("no item selected")),
        }
    }
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["png", "jpg", "jpeg", "gif", "webp", "bmp"]
                .iter()
                .any(|format| ext.eq_ignore_ascii_case(format))
        })
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn open_item(path: &Path) -> io::Result<()> {
    let status = Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("xdg-open failed with {status}")))
    }
}

struct ImageShelf {
    shelf: Shelf,
    list: List,
    kitty: bool,
    preview: Option<(PathBuf, Rect)>,
}

impl ImageShelf {
    fn new() -> io::Result<Self> {
        let mut screen = Self {
            shelf: Shelf::load()?,
            list: List::new("images"),
            kitty: std::env::var_os("KITTY_WINDOW_ID").is_some()
                && std::env::var_os("TMUX").is_none(),
            preview: None,
        };
        screen.refresh_list();
        Ok(screen)
    }

    fn refresh_list(&mut self) {
        self.list.items = self
            .shelf
            .images
            .iter()
            .cloned()
            .map(ImageItem::new)
            .map(|item| item.id)
            .collect();
        self.list.selected = self
            .shelf
            .selected
            .as_deref()
            .and_then(|path| self.shelf.position(path).ok())
            .unwrap_or(0);
        self.list.focused = true;
    }

    fn update(&mut self, change: impl FnOnce(&mut Shelf) -> io::Result<()>) -> io::Result<()> {
        self.shelf = Shelf::update(change)?;
        self.refresh_list();
        Ok(())
    }

    fn select(&mut self, index: usize) -> io::Result<()> {
        let path = self
            .shelf
            .images
            .get(index)
            .ok_or_else(|| invalid("no item selected"))?
            .clone();
        self.update(|shelf| shelf.select(&path))
    }

    fn act(&mut self, code: &KeyEventCode) -> io::Result<()> {
        let index = self.list.selected;
        match code {
            KeyEventCode::Up | KeyEventCode::Char('k') => self.select(index.saturating_sub(1)),
            KeyEventCode::Down | KeyEventCode::Char('j') => {
                self.select((index + 1).min(self.shelf.images.len().saturating_sub(1)))
            }
            KeyEventCode::Char('d') | KeyEventCode::Delete => {
                let path = self.shelf.item(None)?.to_owned();
                self.update(|shelf| shelf.remove(&path))
            }
            KeyEventCode::Char('K' | 'J') => {
                let target = if *code == KeyEventCode::Char('K') {
                    index.saturating_sub(1)
                } else {
                    (index + 1).min(self.shelf.images.len().saturating_sub(1))
                };
                let from = self.shelf.item(None)?.to_owned();
                let to = self.shelf.images[target].clone();
                self.update(|shelf| shelf.move_item(&from, &to))
            }
            KeyEventCode::Enter | KeyEventCode::Char('a') => {
                let path = self.shelf.item(None)?.to_owned();
                std::thread::spawn(move || {
                    if let Err(error) = open_item(&path) {
                        eprintln!("{error}");
                    }
                });
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn sections(area: Rect) -> (Rect, Rect, Rect) {
    let rows = Layout::vertical([Constraint::Min(0), Constraint::Length(4)])
        .margin(1)
        .split(area);
    let panels = if area.width >= 68 {
        Layout::new(
            Direction::Horizontal,
            [Constraint::Percentage(40), Constraint::Percentage(60)],
        )
    } else {
        Layout::new(
            Direction::Vertical,
            [Constraint::Percentage(45), Constraint::Percentage(55)],
        )
    }
    .split(rows[0]);
    (panels[0], panels[1], rows[1])
}

const SHELF_ACTIONS: [(KeyEventCode, &str, &str); 3] = [
    (KeyEventCode::Enter, "Enter", "Open"),
    (KeyEventCode::Char('d'), "D", "Remove"),
    (KeyEventCode::Esc, "Esc", "Close"),
];

fn shelf_buttons(controls: Rect) -> std::rc::Rc<[Rect]> {
    let area = pane().inner(controls);
    Layout::horizontal([Constraint::Fill(1); SHELF_ACTIONS.len()]).split(Rect {
        height: area.height.min(1),
        ..area
    })
}

fn dropped_path(text: &str) -> io::Result<PathBuf> {
    let path = Path::new(text);
    if path.exists() {
        return Ok(path.to_owned());
    }
    if let Some(uri) = text.strip_prefix("file://") {
        let uri = uri
            .strip_prefix("localhost/")
            .map_or(uri.to_owned(), |p| format!("/{p}"));
        if !uri.starts_with('/') {
            return Err(invalid("only local file URLs can be added"));
        }
        let mut bytes = uri.bytes();
        let mut decoded = Vec::with_capacity(uri.len());
        while let Some(byte) = bytes.next() {
            if byte == b'%' {
                let high = bytes.next().and_then(|b| char::from(b).to_digit(16));
                let low = bytes.next().and_then(|b| char::from(b).to_digit(16));
                match high.zip(low) {
                    Some((high, low)) => decoded.push((high * 16 + low) as u8),
                    None => return Err(invalid("invalid file URL escape")),
                }
            } else {
                decoded.push(byte);
            }
        }
        return String::from_utf8(decoded)
            .map(PathBuf::from)
            .map_err(io::Error::other);
    }
    let mut chars = text.chars().peekable();
    let mut unquoted = String::new();
    let mut quote = None;
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(delimiter), ch) if delimiter == ch => quote = None,
            (None, '\'' | '"') => quote = Some(ch),
            (None | Some('"'), '\\') if chars.peek().is_some() => {
                unquoted.extend(chars.next());
            }
            _ => unquoted.push(ch),
        }
    }
    Ok(unquoted.into())
}

fn kitty_preview(preview: Option<&(PathBuf, Rect)>) -> io::Result<()> {
    let mut command = Command::new("kitten");
    command.arg("icat");
    let mut args = vec![
        "--clear".to_owned(),
        "--stdin=no".to_owned(),
        "--transfer-mode=stream".to_owned(),
    ];
    if let Some((path, area)) = preview {
        args.push(format!(
            "--place={}x{}@{}x{}",
            area.width, area.height, area.x, area.y
        ));
        args.push(path.to_string_lossy().into_owned());
    }
    let run = |command: &mut Command| {
        command
            .args(&args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status()
    };
    let status = match run(&mut command) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            run(Command::new("kitty").args(["+kitten", "icat"]))?
        }
        result => result?,
    };
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("Kitty could not display this image"))
    }
}

fn preview_area(area: Rect) -> (Rect, Rect) {
    let (_, preview, _) = sections(area);
    let inner = pane().inner(preview);
    let height = inner.height.min(1);
    (
        Rect { height, ..inner },
        Rect {
            y: inner.y.saturating_add(height),
            height: inner.height.saturating_sub(height),
            ..inner
        },
    )
}

impl Component for ImageShelf {
    fn id(&self) -> ComponentId {
        ComponentId::new("image-shelf")
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, state: &AppState) {
        let accent = Style::default().fg(Color::Cyan);
        frame.render_widget(pane().title(" DEVdots Image Shelf "), area);
        let (list, preview, status) = sections(area);
        let items: Vec<_> = self
            .list
            .items
            .iter()
            .map(|item| ListItem::new(item.as_str()))
            .collect();
        let mut selection = ListState::default().with_selected(Some(self.list.selected));
        frame.render_stateful_widget(
            RatList::new(items)
                .block(pane().title(" Collection ").border_style(accent))
                .highlight_symbol(" › ")
                .highlight_style(
                    Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED),
                ),
            list,
            &mut selection,
        );
        frame.render_widget(pane().title(" Preview ").border_style(accent), preview);
        let (caption, content) = preview_area(area);
        if let Some(path) = &self.shelf.selected {
            frame.render_widget(Paragraph::new(path.display().to_string()), caption);
            let detail = if path.is_dir() {
                "Folder · Press Enter to open"
            } else if !path.exists() {
                "Unavailable · Press d to remove from shelf"
            } else if !is_image(path) {
                "File · Press Enter to open"
            } else if !self.kitty {
                "Image · Press Enter to open"
            } else {
                ""
            };
            frame.render_widget(Paragraph::new(detail), content);
        } else {
            frame.render_widget(
                Paragraph::new("Drag a file or folder here, or paste its path."),
                content,
            );
        }
        frame.render_widget(pane().title(" Controls ").border_style(accent), status);
        for ((_, key, label), button) in SHELF_ACTIONS.iter().zip(shelf_buttons(status).iter()) {
            frame.render_widget(
                Paragraph::new(action_label(key, label, button.width)).style(accent),
                *button,
            );
        }
        let inner = pane().inner(status);
        let text = if state.message.is_empty() {
            "Paste files or folders  ·  ↑↓ Select  ·  J/K Reorder"
        } else {
            &state.message
        };
        frame.render_widget(
            Paragraph::new(text),
            Rect {
                y: inner.y.saturating_add(1),
                height: inner.height.saturating_sub(1),
                ..inner
            },
        );
    }

    fn after_render(&mut self, area: Rect, state: &mut AppState) {
        if !self.kitty {
            return;
        }
        let (_, area) = preview_area(area);
        let preview = self
            .shelf
            .selected
            .as_ref()
            .filter(|path| is_image(path) && path.is_file() && area.width > 0 && area.height > 0)
            .map(|path| (path.clone(), area));
        if preview != self.preview {
            if let Err(error) = kitty_preview(preview.as_ref()) {
                state.set_message(format!("{error}. Press Enter to open the image."));
            }
            self.preview = preview;
        }
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        let outcome = match event {
            Event::Paste(text) => self.update(|shelf| {
                for line in text
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty() && !line.starts_with('#'))
                {
                    shelf.add(&dropped_path(line)?)?;
                }
                Ok(())
            }),
            Event::Key(key)
                if matches!(key.code, KeyEventCode::Char('q' | 'b') | KeyEventCode::Esc) =>
            {
                state.running = false;
                Ok(())
            }
            Event::Key(key) => self.act(&key.code),
            Event::Mouse(MouseCodeEvent::WheelDown { .. }) => self.act(&KeyEventCode::Down),
            Event::Mouse(MouseCodeEvent::WheelUp { .. }) => self.act(&KeyEventCode::Up),
            Event::Mouse(MouseCodeEvent::Press {
                button,
                column,
                row,
            }) => {
                let (list, _, controls) = sections(state.dims);
                let point = Position::new(*column, *row);
                if *button == MouseButton::Left {
                    if let Some(((key, _, _), _)) = SHELF_ACTIONS
                        .iter()
                        .zip(shelf_buttons(controls).iter())
                        .find(|(_, area)| area.contains(point))
                    {
                        if *key == KeyEventCode::Esc {
                            state.running = false;
                            return EventOutcome::Consumed;
                        }
                        return match self.act(key) {
                            Ok(()) => EventOutcome::Consumed,
                            Err(error) => {
                                state.set_message(error.to_string());
                                EventOutcome::Consumed
                            }
                        };
                    }
                }
                let contents = pane().inner(list);
                if !contents.contains(Position::new(*column, *row)) {
                    return EventOutcome::Ignored;
                }
                let offset = self
                    .list
                    .selected
                    .saturating_sub(usize::from(contents.height.saturating_sub(1)));
                let index = offset + usize::from(row - contents.y);
                if *button == MouseButton::Right {
                    let Some(path) = self.shelf.images.get(index).cloned() else {
                        return EventOutcome::Ignored;
                    };
                    self.update(|shelf| shelf.remove(&path))
                } else if *button == MouseButton::Left {
                    self.select(index)
                } else {
                    return EventOutcome::Ignored;
                }
            }
            _ => return EventOutcome::Ignored,
        };
        state.set_message(
            outcome
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default(),
        );
        EventOutcome::Consumed
    }

    fn wants_focus(&self) -> bool {
        true
    }
}

fn print_json<T: Serialize>(value: &T) -> io::Result<()> {
    println!(
        "{}",
        serde_json::to_string(value).map_err(io::Error::other)?
    );
    Ok(())
}

fn run_cli(args: &[String]) -> io::Result<()> {
    if matches!(args, [arg] if matches!(arg.as_str(), "-h" | "--help")) {
        println!("Usage: image-shelf [list [--json] | add PATH... | remove INDEX | select INDEX | move FROM TO | inspect [INDEX] | open [INDEX]]");
        println!("Add files and folders by path. Indices start at zero. DEVDOTS_IMAGE_DIR overrides the Pictures directory.");
        return Ok(());
    }
    let shelf = Shelf::load()?;
    match args {
        [command] if command == "list" => {
            if shelf.images.is_empty() {
                println!("shelf is empty");
            }
            for (index, path) in shelf.images.iter().enumerate() {
                let mark = if shelf.selected.as_ref() == Some(path) {
                    '>'
                } else {
                    ' '
                };
                let item = ImageItem::new(path.clone());
                println!("{mark}{index} [{}] {}", item.id, path.display());
            }
        }
        [command, option] if command == "list" && option == "--json" => {
            print_json(&serde_json::json!({
                "items": shelf.images,
                "images": shelf.images,
                "selected": shelf.selected,
            }))?;
        }
        [command, paths @ ..] if command == "add" && !paths.is_empty() => {
            Shelf::update(|shelf| {
                for path in paths {
                    shelf.add(Path::new(path))?;
                }
                Ok(())
            })?;
        }
        [command, index] if command == "remove" || command == "select" => {
            let path = shelf.item(Some(index))?;
            if command == "remove" {
                Shelf::update(|shelf| shelf.remove(path))?;
            } else {
                Shelf::update(|shelf| shelf.select(path))?;
            }
        }
        [command, from, to] if command == "move" => {
            let from = shelf.item(Some(from))?;
            let to = shelf.item(Some(to))?;
            Shelf::update(|shelf| shelf.move_item(from, to))?;
        }
        [command, rest @ ..] if rest.len() <= 1 && (command == "inspect" || command == "open") => {
            let path = shelf.item(rest.first().map(String::as_str))?;
            if command == "open" {
                open_item(path)?;
            } else {
                print_json(&ImageItem::new(path))?;
            }
        }
        _ => return Err(invalid("invalid arguments. Run image-shelf --help")),
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if matches!(args.as_slice(), [mode] if mode == "--apps")
        || (args.is_empty() && std::env::var_os("DEVDOTS_SHELF_APPS").is_some())
    {
        return launcher::run();
    }
    if !args.is_empty() {
        return run_cli(&args);
    }
    let mut app = App::new()?;
    app.add_component(Box::new(ImageShelf::new()?));
    devdots_desktop_panes::run_popup(app)
}
