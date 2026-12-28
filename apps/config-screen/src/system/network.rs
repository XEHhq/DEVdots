//! Network and Bluetooth panes modeled around one selectable row per device.
use super::{backend, segments, Action, AppState, Key, Panel, Rect, View};
use ratatui::{
    layout::{Constraint, Layout, Position},
    style::{Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
    Frame,
};
use std::thread;

pub(super) struct Device {
    pub id: String,
    pub known: bool,
    pub kind: String,
    pub status: &'static str,
    pub notes: String,
    pub actions: Vec<DeviceAction>,
}

#[derive(Clone)]
pub(super) struct DeviceAction {
    pub key: Key,
    pub label: &'static str,
    pub action: Action,
}

impl DeviceAction {
    pub fn new(key: Key, label: &'static str, action: Action) -> Self {
        Self { key, label, action }
    }
}

#[derive(Default)]
pub(super) struct Details {
    current: Option<(String, Option<Metadata>)>,
    worker: Option<(String, thread::JoinHandle<Option<Metadata>>)>,
}

struct Metadata {
    kind: String,
    battery: Option<u8>,
    signal: Option<i16>,
}

impl Details {
    pub fn update(&mut self, selected: Option<&str>) {
        if self
            .worker
            .as_ref()
            .is_some_and(|(_, work)| work.is_finished())
        {
            let (id, work) = self.worker.take().unwrap();
            self.current = Some((id, work.join().unwrap_or_default()));
        }
        if self.worker.is_none() {
            if let Some(id) =
                selected.filter(|id| self.current.as_ref().is_none_or(|(loaded, _)| loaded != id))
            {
                let id = id.to_owned();
                let address = id.clone();
                self.worker = Some((
                    id,
                    thread::spawn(move || {
                        let info = backend::output("bluetoothctl", &["info", &address]).ok()?;
                        Some(metadata(&info))
                    }),
                ));
            }
        }
    }

    pub fn clear(&mut self) {
        self.current = None;
    }

    fn for_device(&self, id: &str) -> Option<&Metadata> {
        let (current, data) = self.current.as_ref()?;
        (current == id).then_some(data.as_ref()).flatten()
    }
}

fn property<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (key, value) = line.trim().split_once(':')?;
        (key == name).then_some(value.trim())
    })
}

pub(super) fn adapter(text: &str) -> Option<String> {
    let address = text
        .lines()
        .find_map(|line| line.strip_prefix("Controller ")?.split_whitespace().next())?;
    Some(format!(
        "{}  ·  {address}  ·  Powered {}  ·  Discoverable {}",
        property(text, "Alias")
            .or_else(|| property(text, "Name"))
            .unwrap_or("Bluetooth adapter"),
        property(text, "Powered").unwrap_or("unknown"),
        property(text, "Discoverable").unwrap_or("unknown"),
    ))
}

fn number(value: Option<&str>) -> Option<i16> {
    let value = value?;
    value
        .rsplit_once('(')
        .and_then(|(_, decimal)| decimal.strip_suffix(')'))
        .unwrap_or(value)
        .trim()
        .parse()
        .ok()
}

fn metadata(text: &str) -> Metadata {
    let icon = property(text, "Icon").unwrap_or_default();
    let kind = match icon.split('-').next().unwrap_or_default() {
        "audio" => "Audio",
        "computer" => "Computer",
        "phone" => "Phone",
        "input" => "Input",
        _ => "Bluetooth",
    };
    Metadata {
        kind: kind.into(),
        battery: number(property(text, "Battery Percentage"))
            .and_then(|value| u8::try_from(value).ok())
            .filter(|value| *value <= 100),
        signal: number(property(text, "RSSI")),
    }
}

const CONTROLS: [(Key, &str); 3] = [
    (Key::F(2), "Toggle radio"),
    (Key::F(4), "Scan"),
    (Key::F(5), "Refresh"),
];

fn border(title: &str, style: Style) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(title)
        .border_style(style)
        .title_style(Style::default().add_modifier(Modifier::BOLD))
}

struct Panes {
    known: Rect,
    nearby: Rect,
    details: Rect,
    adapter: Rect,
}

fn panes(area: Rect) -> Panes {
    let side_by_side = area.width >= 78;
    let rows = Layout::vertical([
        Constraint::Min(4),
        Constraint::Length(if side_by_side {
            0
        } else {
            area.height.saturating_sub(8).min(6)
        }),
        Constraint::Length(if area.height >= 12 { 4 } else { 3 }),
    ])
    .split(area);
    let columns = Layout::horizontal([
        Constraint::Min(1),
        Constraint::Length(if side_by_side { 34 } else { 0 }),
    ])
    .split(rows[0]);
    let tables = Layout::vertical([Constraint::Fill(1), Constraint::Fill(1)]).split(columns[0]);
    Panes {
        known: tables[0],
        nearby: tables[1],
        details: if side_by_side { columns[1] } else { rows[1] },
        adapter: rows[2],
    }
}

fn body(area: Rect) -> Rect {
    Block::default().borders(Borders::ALL).inner(area)
}

fn table_rows(area: Rect) -> (Rect, Rect) {
    let area = body(area);
    let header_height = u16::from(area.height >= 2);
    let header = Rect {
        height: header_height,
        ..area
    };
    let list = Rect {
        y: header.bottom(),
        height: area.height - header_height,
        ..area
    };
    (header, list)
}

fn action_areas(area: Rect, count: usize) -> std::rc::Rc<[Rect]> {
    if count == 0 {
        return Vec::new().into();
    }
    let inner = body(area);
    segments(
        Rect {
            y: inner.bottom().saturating_sub(1),
            height: inner.height.min(1),
            ..inner
        },
        count,
    )
}

fn columns(area: Rect) -> std::rc::Rc<[Rect]> {
    Layout::horizontal([
        Constraint::Length(3),
        Constraint::Length(10),
        Constraint::Min(1),
        Constraint::Length(11),
    ])
    .split(area)
}

impl Panel {
    fn selected_device(&self) -> Option<&Device> {
        self.visible().get(self.selected)?.device.as_ref()
    }

    pub(super) fn update_device_details(&mut self) {
        let selected = if self.view == View::Bluetooth {
            self.selected_device().map(|device| device.id.clone())
        } else {
            None
        };
        self.device_details.update(selected.as_deref());
    }

    pub(super) fn device_action(&mut self, key: &Key, state: &mut AppState) -> bool {
        let action = self.visible().get(self.selected).and_then(|row| {
            let action = row
                .device
                .as_ref()?
                .actions
                .iter()
                .find(|action| &action.key == key)?;
            Some((
                format!("{} {}", action.label, row.label),
                action.action.clone(),
            ))
        });
        if let Some((label, action)) = action {
            self.run_action(label, action, state);
            return true;
        }
        false
    }

    pub(super) fn move_device_group(&mut self) {
        let current = self.selected_device().map(|device| device.known);
        if let Some(index) = self.visible().iter().position(|row| {
            row.device
                .as_ref()
                .is_some_and(|device| Some(device.known) != current)
        }) {
            self.selected = index;
        }
    }

    fn device_window(&self, known: bool, height: u16) -> Vec<(usize, &super::Row)> {
        let rows: Vec<_> = self
            .visible()
            .into_iter()
            .enumerate()
            .filter(|(_, row)| {
                row.device
                    .as_ref()
                    .is_some_and(|device| device.known == known)
            })
            .collect();
        let count = usize::from(height);
        let offset = rows
            .iter()
            .position(|(index, _)| *index == self.selected)
            .map_or(0, |index| {
                index
                    .saturating_add(1)
                    .saturating_sub(count)
                    .min(rows.len().saturating_sub(count))
            });
        rows.into_iter().skip(offset).take(count).collect()
    }

    pub(super) fn network_page_height(&self, area: Rect) -> u16 {
        let layout = panes(area);
        let area = if self.selected_device().is_some_and(|device| device.known) {
            layout.known
        } else {
            layout.nearby
        };
        table_rows(area).1.height.max(1)
    }

    pub(super) fn render_devices(&self, frame: &mut Frame<'_>, search: Rect, area: Rect) {
        let p = &self.palette;
        let base = Style::default().fg(p.text).bg(p.card);
        let muted = Style::default().fg(p.muted);
        let accent = Style::default().fg(p.accent).add_modifier(Modifier::BOLD);
        let selected = Style::default()
            .fg(p.selected_text)
            .bg(p.selected)
            .add_modifier(Modifier::BOLD);
        let layout = panes(area);
        let wifi = self.view == View::Wifi;
        let rows = self.visible();
        let count = rows.iter().filter(|row| row.device.is_some()).count();
        frame.render_widget(
            Paragraph::new(format!(
                " Filter › {}   ·   {count} found",
                self.filter.value
            ))
            .style(base),
            search,
        );
        for (known, table, title) in [
            (
                true,
                layout.known,
                if wifi {
                    " Saved networks "
                } else {
                    " Paired devices "
                },
            ),
            (
                false,
                layout.nearby,
                if wifi {
                    " Available networks "
                } else {
                    " Nearby devices "
                },
            ),
        ] {
            let focused = self
                .selected_device()
                .is_some_and(|device| device.known == known);
            frame.render_widget(border(title, if focused { accent } else { muted }), table);
            let (header, list) = table_rows(table);
            for (label, column) in ["", if wifi { "Signal" } else { "Type" }, "Name", "Status"]
                .into_iter()
                .zip(columns(header).iter())
            {
                frame.render_widget(Paragraph::new(label).style(accent), *column);
            }
            let devices = self.device_window(known, list.height);
            for (i, (index, row)) in devices.iter().enumerate() {
                let device = row.device.as_ref().unwrap();
                let active = *index == self.selected;
                let style = if active { selected } else { base };
                let area = Rect {
                    y: list.y + i as u16,
                    height: 1,
                    ..list
                };
                frame.render_widget(Block::default().style(style), area);
                let kind = self
                    .device_details
                    .for_device(&device.id)
                    .map_or(device.kind.as_str(), |metadata| metadata.kind.as_str());
                for (label, column) in [
                    if active { " ›" } else { "" },
                    kind,
                    &row.label,
                    device.status,
                ]
                .into_iter()
                .zip(columns(area).iter())
                {
                    frame.render_widget(Paragraph::new(label).style(style), *column);
                }
            }
            if devices.is_empty() && self.worker.is_none() {
                let message = if !self.filter.value.is_empty() {
                    " No matches"
                } else if known {
                    if wifi {
                        " No saved networks in range"
                    } else {
                        " No paired devices"
                    }
                } else if let Some(info) = rows.iter().find(|row| row.device.is_none()) {
                    &info.label
                } else {
                    " No devices found. Try Scan."
                };
                frame.render_widget(Paragraph::new(message).style(muted), list);
            }
        }
        frame.render_widget(border(" Details ", accent), layout.details);
        if let Some(device) = self.selected_device() {
            let inner = body(layout.details);
            let metadata = self.device_details.for_device(&device.id);
            let mut lines = vec![Line::styled(rows[self.selected].label.as_str(), accent)];
            lines.extend(device.notes.lines().map(Line::from));
            if let Some(metadata) = metadata {
                lines.push(Line::from(format!("Type {}", metadata.kind)));
                if let Some(battery) = metadata.battery {
                    lines.push(Line::from(format!("Battery {battery}%")));
                }
                if let Some(signal) = metadata.signal {
                    lines.push(Line::from(format!("Signal {signal} dBm")));
                }
            }
            frame.render_widget(
                Paragraph::new(lines).wrap(Wrap { trim: true }).style(base),
                Rect {
                    height: inner
                        .height
                        .saturating_sub(u16::from(!device.actions.is_empty())),
                    ..inner
                },
            );
            for (action, button) in device
                .actions
                .iter()
                .zip(action_areas(layout.details, device.actions.len()).iter())
            {
                frame.render_widget(
                    Paragraph::new(super::action_label(
                        &super::key_label(&action.key),
                        action.label,
                        button.width,
                    ))
                    .style(base),
                    *button,
                );
            }
        }
        frame.render_widget(
            border(
                if wifi {
                    " Wi-Fi adapter "
                } else {
                    " Bluetooth adapter "
                },
                muted,
            ),
            layout.adapter,
        );
        let adapter = body(layout.adapter);
        let radio = self.rows.iter().find(|row| row.shortcut == Some(Key::F(2)));
        if adapter.height >= 2 {
            let desc = radio
                .and_then(|row| row.detail.as_deref())
                .unwrap_or("Adapter status unavailable");
            frame.render_widget(
                Paragraph::new(desc).style(muted),
                Rect {
                    height: 1,
                    ..adapter
                },
            );
        }
        for ((key, short), button) in CONTROLS
            .iter()
            .zip(action_areas(layout.adapter, CONTROLS.len()).iter())
        {
            let row = self
                .rows
                .iter()
                .find(|row| row.shortcut.as_ref() == Some(key));
            let label = if *key == Key::F(2) && button.width >= 25 {
                row.map_or(*short, |row| row.label.as_str())
            } else {
                *short
            };
            let enabled = self.worker.is_none() && (*key == Key::F(5) || row.is_some());
            frame.render_widget(
                Paragraph::new(super::action_label(
                    &super::key_label(key),
                    label,
                    button.width,
                ))
                .style(if enabled { base } else { muted }),
                *button,
            );
        }
    }

    pub(super) fn click_device_panes(
        &mut self,
        area: Rect,
        point: Position,
        state: &mut AppState,
    ) -> bool {
        let layout = panes(area);
        for ((key, _), button) in CONTROLS
            .iter()
            .zip(action_areas(layout.adapter, CONTROLS.len()).iter())
        {
            if button.contains(point) {
                if *key == Key::F(5) {
                    self.load(None);
                } else {
                    self.service_key(key);
                }
                return true;
            }
        }
        if let Some(device) = self.selected_device() {
            let key = device
                .actions
                .iter()
                .zip(action_areas(layout.details, device.actions.len()).iter())
                .find(|(_, button)| button.contains(point))
                .map(|(action, _)| action.key.clone());
            if let Some(key) = key {
                self.device_action(&key, state);
                return true;
            }
        }
        for (known, table) in [(true, layout.known), (false, layout.nearby)] {
            let list = table_rows(table).1;
            if list.contains(point) {
                if let Some((index, _)) = self
                    .device_window(known, list.height)
                    .get(usize::from(point.y - list.y))
                {
                    self.selected = *index;
                }
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_bluetooth_details_and_omits_unavailable_values() {
        let info =
            metadata("Icon: audio-headset\nBattery Percentage: 0x45 (69)\nRSSI: 0xffffffbb (-69)");
        assert_eq!(info.kind, "Audio");
        assert_eq!(info.battery, Some(69));
        assert_eq!(info.signal, Some(-69));
        assert_eq!(metadata("Battery Percentage: -1").battery, None);
    }

    #[test]
    fn keeps_adapter_and_device_actions_separate_at_both_widths() {
        for width in [55, 100] {
            let layout = panes(Rect::new(4, 6, width, 20));
            assert!(!layout.known.is_empty());
            assert!(!layout.nearby.is_empty());
            assert!(!layout.details.is_empty());
            assert!(layout.known.intersection(layout.details).is_empty());
            assert!(layout.nearby.intersection(layout.adapter).is_empty());
            assert!(layout.details.intersection(layout.adapter).is_empty());
        }
    }
}
