//! Live, read-only desktop system monitor.
use super::{backend, group_box, input, Palette, PANEL_LAYOUT};
use quickshelf::{
    components::Input,
    event::{KeyEventCode as Key, MouseButton, MouseCodeEvent as Mouse},
    state::AppState,
    App, Component, ComponentId, Event, EventOutcome,
};
use ratatui::{
    layout::{Constraint, Layout, Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Sparkline},
    Frame,
};
use std::{
    collections::{HashMap, VecDeque},
    fs, io, thread,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Process {
    pid: u32,
    cpu: f64,
    ticks: Option<(u64, u64)>,
    memory: u64,
    name: String,
}

#[derive(Default)]
struct Sample {
    tick: Option<Instant>,
    cpu: (u64, u64),
    cores: usize,
    load: String,
    ram: (u64, u64),
    swap: (u64, u64),
    disk: Option<(u64, u64)>,
    network: HashMap<String, (u64, u64)>,
    uptime: u64,
    processes: Vec<Process>,
}

fn cpu_ticks(line: &str) -> (u64, u64) {
    let ticks: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|field| field.parse().ok())
        .collect();
    let idle = ticks.get(3..5).unwrap_or_default().iter().sum();
    (ticks.iter().sum(), idle)
}

fn process_ticks(stat: &str) -> Option<(u64, u64)> {
    // comm can contain spaces and closing parentheses; the numeric fields follow the last ")".
    let (_, fields) = stat.rsplit_once(") ")?;
    let mut fields = fields.split_whitespace().skip(11);
    let user = fields.next()?.parse::<u64>().ok()?;
    let system = fields.next()?.parse::<u64>().ok()?;
    let start = fields.nth(6)?.parse::<u64>().ok()?;
    Some((start, user.saturating_add(system)))
}

fn sample() -> io::Result<Sample> {
    let stat = fs::read_to_string("/proc/stat")?;
    let memory = fs::read_to_string("/proc/meminfo")?;
    let stats = |key: &str| {
        memory
            .lines()
            .find_map(|line| {
                line.strip_prefix(key)?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
            .unwrap_or_default()
    };
    let load = fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let uptime = fs::read_to_string("/proc/uptime").unwrap_or_default();
    let traffic = fs::read_to_string("/proc/net/dev").unwrap_or_default();
    let network = traffic
        .lines()
        .filter_map(|line| {
            let (name, fields) = line.split_once(':')?;
            let mut fields = fields.split_whitespace();
            let bytes_in = fields.next()?.parse().ok()?;
            let bytes_out = fields.nth(7)?.parse().ok()?;
            let name = name.trim();
            (name != "lo").then(|| (name.to_owned(), (bytes_in, bytes_out)))
        })
        .collect();
    let df = backend::output("df", &["-Pk", "/"]).unwrap_or_default();
    let disk = df.lines().last().and_then(|line| {
        let mut fields = line.split_whitespace().skip(1);
        let total = fields.next()?.parse::<u64>().ok()?;
        let used = fields.next()?.parse::<u64>().ok()?;
        Some((used, total))
    });
    let ps = backend::output("ps", &["-eo", "pid=,pcpu=,rss=,comm="]).map_err(io::Error::other)?;
    let processes = ps
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse::<u32>().ok()?;
            let ticks = fs::read_to_string(format!("/proc/{pid}/stat"))
                .ok()
                .and_then(|stat| process_ticks(&stat));
            Some(Process {
                pid,
                ticks,
                cpu: fields.next()?.parse().ok()?,
                memory: fields.next()?.parse().ok()?,
                name: fields
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .filter(|c| !c.is_control())
                    .collect(),
            })
        })
        .collect();
    let total = stats("MemTotal:");
    let swap = stats("SwapTotal:");
    Ok(Sample {
        tick: Some(Instant::now()),
        cpu: cpu_ticks(stat.lines().next().unwrap_or_default()),
        cores: stat
            .lines()
            .skip(1)
            .take_while(|line| line.starts_with("cpu"))
            .count(),
        load: load
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join("  "),
        ram: (total.saturating_sub(stats("MemAvailable:")), total),
        swap: (swap.saturating_sub(stats("SwapFree:")), swap),
        disk,
        network,
        uptime: uptime
            .split('.')
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
        processes,
    })
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Sort {
    #[default]
    Cpu,
    Memory,
    Pid,
}

const SORTS: [(Sort, &str); 3] = [
    (Sort::Cpu, "CPU"),
    (Sort::Memory, "Memory"),
    (Sort::Pid, "PID"),
];

struct Monitor {
    current: Sample,
    cpu: VecDeque<u64>,
    ram: VecDeque<u64>,
    rx: u64,
    tx: u64,
    work: Option<thread::JoinHandle<io::Result<Sample>>>,
    next: Instant,
    filter: Input,
    sort: Sort,
    offset: usize,
    error: Option<String>,
    palette: Palette,
}

fn percent(used: u64, total: u64) -> u64 {
    used.saturating_mul(100)
        .checked_div(total)
        .unwrap_or(0)
        .min(100)
}

fn push(series: &mut VecDeque<u64>, value: u64) {
    if series.len() == 60 {
        series.pop_front();
    }
    series.push_back(value);
}

impl Monitor {
    fn update(&mut self, mut sample: Sample) {
        if let (Some(then), Some(now)) = (self.current.tick, sample.tick) {
            let delta = sample.cpu.0.saturating_sub(self.current.cpu.0);
            let idle = sample.cpu.1.saturating_sub(self.current.cpu.1);
            push(&mut self.cpu, percent(delta.saturating_sub(idle), delta));
            if delta > 0 {
                let previous: HashMap<_, _> = self
                    .current
                    .processes
                    .iter()
                    .filter_map(|process| Some((process.pid, process.ticks?)))
                    .collect();
                for process in &mut sample.processes {
                    if let (Some((start, ticks)), Some(&(before, old_ticks))) =
                        (process.ticks, previous.get(&process.pid))
                    {
                        if start == before {
                            process.cpu = ticks.saturating_sub(old_ticks) as f64
                                * 100.0
                                * sample.cores.max(1) as f64
                                / delta as f64;
                        }
                    }
                }
            }

            let elapsed = now.saturating_duration_since(then).as_secs_f64().max(0.001);
            let (rx, tx) = sample
                .network
                .iter()
                .filter_map(|(name, &(rx, tx))| {
                    let &(prev_rx, prev_tx) = self.current.network.get(name)?;
                    Some((rx.saturating_sub(prev_rx), tx.saturating_sub(prev_tx)))
                })
                .fold((0u64, 0u64), |(a, b), (c, d)| {
                    (a.saturating_add(c), b.saturating_add(d))
                });
            self.rx = (rx as f64 / elapsed) as u64;
            self.tx = (tx as f64 / elapsed) as u64;
        }
        push(&mut self.ram, percent(sample.ram.0, sample.ram.1));
        self.sort_processes(&mut sample.processes);
        self.current = sample;
    }

    fn sort_processes(&self, processes: &mut [Process]) {
        processes.sort_by(|a, b| {
            match self.sort {
                Sort::Cpu => b.cpu.total_cmp(&a.cpu),
                Sort::Memory => b.memory.cmp(&a.memory),
                Sort::Pid => a.pid.cmp(&b.pid),
            }
            .then_with(|| a.pid.cmp(&b.pid))
        });
    }

    fn visible(&self) -> impl Iterator<Item = &Process> {
        let filter = self.filter.value.to_lowercase();
        self.current.processes.iter().filter(move |process| {
            filter.is_empty()
                || process.name.to_lowercase().contains(&filter)
                || process.pid.to_string().starts_with(&filter)
        })
    }
}

fn size_kib(kib: u64) -> String {
    if kib >= 1024 * 1024 {
        format!("{:.1} GiB", kib as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.0} MiB", kib as f64 / 1024.0)
    }
}

fn usage((used, total): (u64, u64)) -> String {
    format!("{} / {}", size_kib(used), size_kib(total))
}

fn chart(
    frame: &mut Frame<'_>,
    area: Rect,
    label: String,
    points: &VecDeque<u64>,
    palette: &Palette,
) {
    let accent = Style::default().fg(palette.accent);
    let visible = usize::from(area.width.saturating_sub(2));
    let values: Vec<_> = points
        .iter()
        .skip(points.len().saturating_sub(visible))
        .copied()
        .collect();
    frame.render_widget(
        Sparkline::default()
            .data(&values)
            .max(100)
            .style(accent)
            .block(
                Block::default()
                    .title(label)
                    .borders(Borders::ALL)
                    .style(Style::default().fg(palette.text).bg(palette.card)),
            ),
        area,
    );
}

fn monitor_areas(area: Rect) -> [Rect; 6] {
    let content = PANEL_LAYOUT.split(area).main_content;
    let rows = Layout::vertical([
        Constraint::Length(if content.height >= 17 { 5 } else { 3 }),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .split(content);
    let processes = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .split(group_box().inner(rows[2]));
    [
        rows[0],
        rows[1],
        processes[0],
        processes[1],
        processes[2],
        rows[2],
    ]
}

fn sort_areas(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::horizontal([Constraint::Fill(1); 3]).split(area)
}

impl Component for Monitor {
    fn id(&self) -> ComponentId {
        ComponentId::new("system-monitor")
    }
    fn wants_focus(&self) -> bool {
        true
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect, _: &AppState) {
        let p = &self.palette;
        let base = Style::default().bg(p.surface).fg(p.text);
        let card = Style::default().bg(p.card).fg(p.text);
        let accent = Style::default().fg(p.accent).add_modifier(Modifier::BOLD);
        let selected = Style::default()
            .bg(p.selected)
            .fg(p.selected_text)
            .add_modifier(Modifier::BOLD);
        let layout = PANEL_LAYOUT.split(area);
        frame.render_widget(Block::default().style(base), area);
        frame.render_widget(
            Block::default()
                .title(" System monitor ")
                .borders(Borders::ALL)
                .border_style(accent),
            layout.frame,
        );
        frame.render_widget(
            Paragraph::new(format!(
                "CPU load   {}     Uptime  {}h {:02}m",
                self.current.load,
                self.current.uptime / 3600,
                self.current.uptime / 60 % 60
            ))
            .style(accent),
            layout.header,
        );
        let rows = monitor_areas(area);
        let charts = Layout::horizontal([Constraint::Fill(1); 2]).split(rows[0]);
        let cpu = self
            .cpu
            .back()
            .map_or_else(|| "sampling".into(), |value| format!("{value}%"));
        chart(
            frame,
            charts[0],
            format!(" CPU · {cpu} · {} threads ", self.current.cores),
            &self.cpu,
            p,
        );
        chart(
            frame,
            charts[1],
            format!(" Memory · {} ", usage(self.current.ram)),
            &self.ram,
            p,
        );
        let disk = self
            .current
            .disk
            .map_or_else(|| "unavailable".into(), usage);
        let summary = format!(
            "Swap  {}     Disk /  {disk}\nNetwork  ↓ {:.1} KiB/s  ↑ {:.1} KiB/s",
            if self.current.swap.1 == 0 {
                "off".into()
            } else {
                usage(self.current.swap)
            },
            self.rx as f64 / 1024.0,
            self.tx as f64 / 1024.0
        );
        frame.render_widget(Paragraph::new(summary).style(card), rows[1]);
        frame.render_widget(
            group_box().title(" Processes ").border_style(accent),
            rows[5],
        );
        for ((sort, label), rect) in SORTS.into_iter().zip(sort_areas(rows[2]).iter()) {
            frame.render_widget(
                Paragraph::new(format!("  [ Sort · {label} ]")).style(if sort == self.sort {
                    selected
                } else {
                    card
                }),
                *rect,
            );
        }
        frame.render_widget(
            Paragraph::new(format!(
                "PID       CPU       RAM         PROCESS   /   Search: {}",
                self.filter.value
            ))
            .style(accent),
            rows[3],
        );
        let rows_height = usize::from(rows[4].height);
        let count = self.visible().count();
        for (index, process) in self
            .visible()
            .skip(self.offset.min(count.saturating_sub(rows_height)))
            .take(rows_height)
            .enumerate()
        {
            let style = if index % 2 == 0 { card } else { base };
            let line = Line::from(vec![
                Span::styled(
                    format!(
                        "{:<9} {:>5.1}%    {:>10}   ",
                        process.pid,
                        process.cpu,
                        size_kib(process.memory)
                    ),
                    style,
                ),
                Span::styled(&process.name, style),
            ]);
            frame.render_widget(
                Paragraph::new(line).style(style),
                Rect {
                    y: rows[4].y + index as u16,
                    height: 1,
                    ..rows[4]
                },
            );
        }
        let status = self.error.as_deref().unwrap_or(
            "Type to filter  ·  ←/→ or click to sort  ·  ↑/↓ or wheel to scroll  ·  Esc close",
        );
        frame.render_widget(Paragraph::new(status).style(base), layout.footer);
    }

    fn after_render(&mut self, _: Rect, _: &mut AppState) {
        if self.work.as_ref().is_some_and(|job| job.is_finished()) {
            match self.work.take().unwrap().join() {
                Ok(Ok(sample)) => {
                    self.error = None;
                    self.update(sample);
                }
                Ok(Err(error)) => self.error = Some(error.to_string()),
                Err(_) => self.error = Some("System sampling stopped".into()),
            }
        }
        if self.work.is_none() && Instant::now() >= self.next {
            self.next = Instant::now() + Duration::from_secs(1);
            self.work = Some(thread::spawn(sample));
        }
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        let mut sort = None;
        let page = usize::from(monitor_areas(state.dims)[4].height.max(1));
        match event {
            Event::Key(key) => match key.code {
                Key::Esc => state.running = false,
                Key::Left | Key::Right => {
                    let index = SORTS
                        .iter()
                        .position(|(sort, _)| *sort == self.sort)
                        .unwrap_or(0);
                    let step = if key.code == Key::Right {
                        1
                    } else {
                        SORTS.len() - 1
                    };
                    sort = Some(SORTS[(index + step) % SORTS.len()].0);
                }
                Key::Down => self.offset = self.offset.saturating_add(1),
                Key::Up => self.offset = self.offset.saturating_sub(1),
                Key::PageDown => self.offset = self.offset.saturating_add(page),
                Key::PageUp => self.offset = self.offset.saturating_sub(page),
                _ => {
                    self.filter.handle_event(event, state);
                    self.offset = 0;
                }
            },
            Event::Paste(_) => {
                self.filter.handle_event(event, state);
                self.offset = 0;
            }
            Event::Mouse(Mouse::WheelDown { .. }) => self.offset = self.offset.saturating_add(3),
            Event::Mouse(Mouse::WheelUp { .. }) => self.offset = self.offset.saturating_sub(3),
            Event::Mouse(Mouse::Press {
                button: MouseButton::Left,
                column,
                row,
            }) => {
                sort = SORTS
                    .into_iter()
                    .zip(sort_areas(monitor_areas(state.dims)[2]).iter())
                    .find(|(_, area)| area.contains(Position::new(*column, *row)))
                    .map(|((sort, _), _)| sort);
            }
            _ => return EventOutcome::Ignored,
        }
        if let Some(sort) = sort {
            self.sort = sort;
            let mut processes = std::mem::take(&mut self.current.processes);
            self.sort_processes(&mut processes);
            self.current.processes = processes;
            self.offset = 0;
        }
        self.offset = self.offset.min(self.visible().count().saturating_sub(page));
        EventOutcome::Consumed
    }
}

pub(super) fn run() -> io::Result<()> {
    let mut app = App::new()?;
    app.add_component(Box::new(Monitor {
        current: Sample::default(),
        cpu: VecDeque::new(),
        ram: VecDeque::new(),
        rx: 0,
        tx: 0,
        work: None,
        next: Instant::now(),
        filter: input("monitor-filter"),
        sort: Sort::default(),
        offset: 0,
        error: None,
        palette: Palette::load(),
    }));
    devdots_desktop_panes::run_popup(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_guest_time_is_not_double_counted() {
        assert_eq!(cpu_ticks("cpu  10 2 3 100 4 0 0 1 8 9"), (120, 104));
        assert_eq!(percent(20, 100), 20);
        assert_eq!(percent(0, 0), 0);
        assert_eq!(
            process_ticks("987 (job ) with spaces) S 0 0 0 0 0 0 0 0 0 0 12 7 0 0 0 0 0 0 1234"),
            Some((1234, 19)),
        );
    }
}
