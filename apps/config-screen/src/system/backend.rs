use super::{
    clipboard,
    network::{self, Device, DeviceAction},
    slider::{Level, Target},
    Action, Key, PanelResult, Row, Thumbnail, View,
};
use ratatui::style::Color;
use std::{
    collections::HashSet,
    env,
    ffi::{OsStr, OsString},
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Clone)]
pub(super) struct Invocation {
    program: OsString,
    args: Vec<OsString>,
    input: Option<Vec<u8>>,
    private: bool,
}

pub(super) fn command(
    program: impl Into<OsString>,
    args: impl IntoIterator<Item = impl Into<OsString>>,
) -> Invocation {
    Invocation {
        program: program.into(),
        args: args.into_iter().map(Into::into).collect(),
        input: None,
        private: false,
    }
}

fn visible_text(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn devdots() -> PathBuf {
    env::var_os("XDG_BIN_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".local/bin")))
        .unwrap_or_default()
        .join("devdots")
}

pub(super) fn open(invocation: Invocation) -> Result<(), String> {
    let program = &invocation.program;
    let mut child = Command::new("setsid")
        .args(["--wait", "--"])
        .arg(program)
        .args(invocation.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{}: {error}", program.to_string_lossy()))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn run(invocation: Invocation) -> Result<Vec<u8>, String> {
    let program = invocation.program.to_string_lossy();
    let mut child = Command::new("timeout")
        .args(["--kill-after=2s", "35s"])
        .arg(&invocation.program)
        .args(invocation.args)
        .env("LC_ALL", "C.UTF-8")
        .stdin(if invocation.input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if invocation.program == "wl-copy" && invocation.private {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stderr(if invocation.program == "wl-copy" {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .spawn()
        .map_err(|error| format!("{program}: {error}"))?;
    let writer = invocation.input.map(|input| {
        let mut stdin = child.stdin.take().expect("piped backend input");
        // Drain stdout and stderr concurrently when the input can be clipboard data.
        std::thread::spawn(move || stdin.write_all(&input))
    });
    let output = child
        .wait_with_output()
        .map_err(|error| format!("{program}: {error}"))?;
    if let Some(writer) = writer {
        if let Ok(Err(error)) = writer.join() {
            if output.status.success() {
                return Err(format!("{program}: {error}"));
            }
        }
    }
    if output.status.success() {
        return Ok(output.stdout);
    }
    if invocation.private {
        return Err(format!(
            "{program} failed. Check the service and try again."
        ));
    }
    let detail = String::from_utf8_lossy(&output.stderr);
    let detail = detail
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| visible_text(line).chars().take(180).collect::<String>())
        .unwrap_or_else(|| format!("exited with {}", output.status));
    Err(format!("{program}: {detail}"))
}

pub(super) fn execute(invocation: Invocation) -> Result<Vec<u8>, String> {
    run(invocation)
}

pub(super) fn copy_clip(payload: Vec<u8>, kind: &str) -> Result<Vec<u8>, String> {
    let args = if kind == "text" {
        vec!["--type", "text/plain;charset=utf-8"]
    } else {
        vec![]
    };
    let mut invocation = command("wl-copy", args);
    invocation.private = true;
    invocation.input = Some(payload);
    run(invocation)
}

pub(super) fn old_clips() -> Option<Vec<(i64, Vec<u8>)>> {
    let history = run(command("cliphist", ["list"])).ok()?;
    Some(
        history
            .split(|b| *b == b'\n')
            .filter_map(|line| {
                let tab = line.iter().position(|b| *b == b'\t')?;
                let id = std::str::from_utf8(&line[..tab]).ok()?.parse().ok()?;
                Some((id, line.to_vec()))
            })
            .collect(),
    )
}

pub(super) fn decode_clip(entry: &[u8]) -> Result<Vec<u8>, String> {
    let mut invocation = command("cliphist", ["decode"]);
    invocation.private = true;
    let mut input = entry.to_vec();
    input.push(b'\n');
    invocation.input = Some(input);
    run(invocation)
}

pub(super) fn output(program: &str, args: &[&str]) -> Result<String, String> {
    run(command(program, args.iter().copied()))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

fn action(label: impl Into<String>, program: &str, args: &[&str]) -> Row {
    Row::new(
        label,
        Action::Command(command(program, args.iter().copied())),
    )
}

fn confirm(label: &str, program: &str, args: &[&str]) -> Row {
    Row::new(
        label,
        Action::Confirm(command(program, args.iter().copied())),
    )
}

fn info(label: impl Into<String>) -> Row {
    Row::new(label, Action::Info)
}

/// nmcli terse output escapes literal separators and backslashes.
fn nm_fields(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut escaped = false;
    for ch in line.chars() {
        match ch {
            _ if escaped => {
                fields.last_mut().unwrap().push(ch);
                escaped = false;
            }
            '\\' => escaped = true,
            ':' => fields.push(String::new()),
            _ => fields.last_mut().unwrap().push(ch),
        }
    }
    fields
}

fn wifi() -> PanelResult {
    let enabled = output("nmcli", &["radio", "wifi"])?.trim() == "enabled";
    let mut rows = vec![action(
        if enabled {
            "Turn Wi-Fi off"
        } else {
            "Turn Wi-Fi on"
        },
        "nmcli",
        &["radio", "wifi", if enabled { "off" } else { "on" }],
    )
    .shortcut(Key::F(2))];
    rows[0].detail = Some(
        if enabled {
            "Wi-Fi powered on"
        } else {
            "Wi-Fi powered off"
        }
        .into(),
    );
    if !enabled {
        return Ok(rows);
    }
    rows.push(
        action(
            "Scan for networks",
            "nmcli",
            &["device", "wifi", "list", "--rescan", "yes"],
        )
        .shortcut(Key::F(4)),
    );
    let saved = output("nmcli", &["-t", "-f", "UUID,TYPE", "connection", "show"])?;
    let mut profiles = std::collections::HashMap::new();
    for line in saved.lines() {
        let fields = nm_fields(line);
        if let [uuid, kind] = fields.as_slice() {
            if matches!(kind.as_str(), "802-11-wireless" | "wifi") {
                if let Ok(ssid) = output(
                    "nmcli",
                    &[
                        "-g",
                        "802-11-wireless.ssid",
                        "connection",
                        "show",
                        "uuid",
                        uuid,
                    ],
                ) {
                    profiles.insert(ssid.trim_end_matches('\n').to_owned(), uuid.clone());
                }
            }
        }
    }
    let networks = output(
        "nmcli",
        &[
            "-t",
            "--escape",
            "yes",
            "-f",
            "IN-USE,SSID,SIGNAL,SECURITY",
            "device",
            "wifi",
            "list",
            "--rescan",
            "no",
        ],
    )?;
    let mut entries: Vec<_> = networks.lines().map(nm_fields).collect();
    entries.sort_by_key(|fields| {
        (
            fields.first().is_none_or(|active| active != "*")
                && fields
                    .get(1)
                    .is_none_or(|ssid| !profiles.contains_key(ssid)),
            fields.first().is_none_or(|active| active != "*"),
            std::cmp::Reverse(fields.get(2).and_then(|signal| signal.parse::<u16>().ok())),
        )
    });
    let mut seen = HashSet::new();
    for fields in entries {
        let [active, ssid, signal, security] = fields.as_slice() else {
            continue;
        };
        if ssid.is_empty() || !seen.insert((ssid.clone(), security.clone())) {
            continue;
        }
        let active = active == "*";
        let profile = profiles.get(ssid);
        let personal = security
            .split_whitespace()
            .any(|word| matches!(word, "WPA1" | "WPA2" | "WPA3" | "WPA"))
            && !security.contains("802.1X");
        let open = security.is_empty() || matches!(security.as_str(), "--" | "OWE");
        let mut actions = Vec::new();
        if let Some(uuid) = profile {
            let (verb, label) = if active {
                ("down", "Disconnect")
            } else {
                ("up", "Connect")
            };
            actions.push(DeviceAction::new(
                Key::Enter,
                label,
                Action::Command(command(
                    "nmcli",
                    [
                        "--wait",
                        if active { "12" } else { "18" },
                        "connection",
                        verb,
                        "uuid",
                        uuid,
                    ],
                )),
            ));
            if !active && personal {
                actions.push(DeviceAction::new(
                    Key::F(3),
                    "Password",
                    Action::WifiPassword(ssid.clone()),
                ));
            }
            actions.push(DeviceAction::new(
                Key::Delete,
                "Forget",
                Action::Confirm(command("nmcli", ["connection", "delete", "uuid", uuid])),
            ));
        } else if !active && personal {
            actions.push(DeviceAction::new(
                Key::Enter,
                "Connect",
                Action::WifiPassword(ssid.clone()),
            ));
        } else if !active && open {
            actions.push(DeviceAction::new(
                Key::Enter,
                "Connect",
                Action::Command(command(
                    "nmcli",
                    ["--wait", "18", "device", "wifi", "connect", ssid],
                )),
            ));
        }
        let status = if active {
            "Connected"
        } else if profile.is_some() {
            "Saved"
        } else {
            "Available"
        };
        let security_label = if security.is_empty() || security == "--" {
            "Open"
        } else {
            security
        };
        let mut notes = format!("{status}\nSignal {signal}%\nSecurity {security_label}");
        if actions.is_empty() && !active {
            notes.push_str("\nUse a saved NetworkManager profile");
        }
        let mut row = info(visible_text(ssid));
        row.device = Some(Device {
            id: format!("{ssid}\n{security}"),
            known: active || profile.is_some(),
            kind: format!("{signal}%"),
            status,
            notes,
            actions,
        });
        rows.push(row);
    }
    if seen.is_empty() {
        rows.push(info("No networks found. Try a new scan."));
    }
    Ok(rows)
}

pub(super) fn wifi_password(ssid: &str, password: String) -> Invocation {
    let mut command = command(
        "nmcli",
        ["--ask", "--wait", "18", "device", "wifi", "connect", ssid],
    );
    command.private = true;
    let mut bytes = password.into_bytes();
    bytes.push(b'\n');
    command.input = Some(bytes);
    command
}

fn bluetooth_devices(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(|line| line.strip_prefix("Device ")?.split_once(' '))
}

fn bluetooth() -> PanelResult {
    let controller = output("bluetoothctl", &["show"])?;
    if !controller
        .lines()
        .any(|line| line.starts_with("Controller "))
    {
        return Ok(vec![info("No Bluetooth controller found")]);
    }
    let powered = controller.lines().any(|line| line.trim() == "Powered: yes");
    let mut rows = vec![action(
        if powered {
            "Turn Bluetooth off"
        } else {
            "Turn Bluetooth on"
        },
        "bluetoothctl",
        &["power", if powered { "off" } else { "on" }],
    )
    .shortcut(Key::F(2))];
    rows[0].detail = network::adapter(&controller).map(|text| visible_text(&text));
    if !powered {
        return Ok(rows);
    }
    rows.push(
        action(
            "Scan nearby devices (6 seconds)",
            "bluetoothctl",
            &["--timeout", "6", "scan", "on"],
        )
        .shortcut(Key::F(4)),
    );
    let paired = output("bluetoothctl", &["devices", "Paired"])?;
    let connected = output("bluetoothctl", &["devices", "Connected"])?;
    let devices = output("bluetoothctl", &["devices"])?;
    let paired: HashSet<_> = bluetooth_devices(&paired).map(|(mac, _)| mac).collect();
    let connected: HashSet<_> = bluetooth_devices(&connected).map(|(mac, _)| mac).collect();
    let mut devices: Vec<_> = bluetooth_devices(&devices).collect();
    devices.sort_by_key(|(mac, name)| {
        (
            !connected.contains(mac),
            !paired.contains(mac),
            name.to_lowercase(),
        )
    });
    for (mac, name) in devices {
        let is_connected = connected.contains(mac);
        let known = is_connected || paired.contains(mac);
        let status = if is_connected {
            "Connected"
        } else if known {
            "Paired"
        } else {
            "Nearby"
        };
        let (label, primary) = if is_connected {
            (
                "Disconnect",
                Action::Command(command(
                    "bluetoothctl",
                    ["--timeout", "12", "disconnect", mac],
                )),
            )
        } else if known {
            (
                "Connect",
                Action::Command(command("bluetoothctl", ["--timeout", "15", "connect", mac])),
            )
        } else {
            (
                "Pair",
                Action::Confirm(command(
                    "bluetoothctl",
                    ["--agent", "NoInputNoOutput", "--timeout", "25", "pair", mac],
                )),
            )
        };
        let mut actions = vec![DeviceAction::new(Key::Enter, label, primary)];
        if known {
            actions.push(DeviceAction::new(
                Key::Delete,
                "Remove",
                Action::Confirm(command("bluetoothctl", ["remove", mac])),
            ));
        }
        let mut row = info(visible_text(name));
        row.device = Some(Device {
            id: mac.into(),
            known,
            kind: "Bluetooth".into(),
            status,
            notes: format!("{status}\nAddress {mac}"),
            actions,
        });
        rows.push(row);
    }
    if rows.len() == 2 {
        rows.push(info(
            "No devices found. Start a scan with your device discoverable.",
        ));
    }
    Ok(rows)
}

fn audio() -> PanelResult {
    let mut rows = Vec::new();
    for (kind, key, name, target) in [
        ("sink", "@DEFAULT_SINK@", "Output", Target::Output),
        ("source", "@DEFAULT_SOURCE@", "Input", Target::Input),
    ] {
        let volume = format!("get-{kind}-volume");
        let mute = format!("get-{kind}-mute");
        let status = output("pactl", &[&volume, key]);
        let Ok(status) = status else {
            rows.push(info(format!("{name} · {}", status.unwrap_err())).control());
            continue;
        };
        let percent = status
            .split_whitespace()
            .find(|token| token.ends_with('%'))
            .unwrap_or("unknown");
        let muted = output("pactl", &[&mute, key])?.trim() == "Mute: yes";
        if let Some(value) = parse_percent(percent) {
            rows.push(
                Row::new(
                    format!("{name} volume{}", if muted { " · Muted" } else { "" }),
                    Action::Level(Level {
                        target,
                        value,
                        min: 0,
                    }),
                )
                .control(),
            );
        } else {
            rows.push(info(format!("{name} volume unavailable")).control());
        }
        let set_mute = format!("set-{kind}-mute");
        rows.push(
            action(
                format!("{} {name}", if muted { "Unmute" } else { "Mute" }),
                "pactl",
                &[&set_mute, key, "toggle"],
            )
            .shortcut(if kind == "sink" { Key::F(2) } else { Key::F(3) }),
        );
        let devices = output("pactl", &["-f", "json", "list", &format!("{kind}s")])?;
        let devices: Vec<serde_json::Value> = serde_json::from_str(&devices)
            .map_err(|e| format!("Could not read audio devices: {e}"))?;
        let active = output("pactl", &[&format!("get-default-{kind}")])?;
        for device in devices {
            let Some(id) = device["name"].as_str() else {
                continue;
            };
            let label = visible_text(device["description"].as_str().unwrap_or(id));
            if active.trim() == id {
                rows.push(info(format!("{label}  ·  Default {name}")));
            } else {
                rows.push(action(
                    format!("Use {name} · {label}"),
                    "pactl",
                    &[&format!("set-default-{kind}"), id],
                ));
            }
        }
    }
    rows.sort_by_key(|row| !row.control);
    Ok(rows)
}

fn parse_percent(value: &str) -> Option<u16> {
    value.strip_suffix('%')?.parse().ok()
}

fn brightness() -> PanelResult {
    let status = output("brightnessctl", &["-c", "backlight", "-m"])?;
    let value = status
        .lines()
        .next()
        .and_then(|line| line.split(',').nth(3))
        .and_then(parse_percent)
        .ok_or("No adjustable display backlight found")?;
    let level = Level {
        target: Target::Backlight,
        value,
        min: 1,
    };
    let mut rows = vec![Row::new("Backlight", Action::Level(level)).control()];
    for (label, value) in [
        ("Dim · 15%", 15),
        ("Comfortable · 40%", 40),
        ("Bright · 70%", 70),
        ("Maximum · 100%", 100),
    ] {
        rows.push(Row::new(label, Action::Command(level.set(value))));
    }
    Ok(rows)
}

fn profiles() -> PanelResult {
    let profiles = output("powerprofilesctl", &["list"])?;
    let mut rows = Vec::new();
    for line in profiles.lines() {
        if let Some(profile) = line.trim().trim_start_matches('*').trim().strip_suffix(':') {
            if matches!(profile, "performance" | "balanced" | "power-saver") {
                if line.trim_start().starts_with('*') {
                    rows.push(info(format!("{profile}  ·  Active")));
                } else {
                    rows.push(action(profile, "powerprofilesctl", &["set", profile]));
                }
            }
        }
    }
    if rows.is_empty() {
        rows.push(info("No power profiles available"));
    }
    Ok(rows)
}

fn walk(root: &Path, limit: usize, mut visit: impl FnMut(&Path, bool)) {
    let mut pending = vec![root.to_owned()];
    let mut count = 0;
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path.clone());
            } else if !kind.is_file() && !kind.is_symlink() {
                continue;
            }
            visit(&path, kind.is_dir());
            count += 1;
            if count >= limit {
                return;
            }
        }
    }
}

fn wallpapers(live: bool) -> PanelResult {
    let root = env::var_os("WALLPAPER_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join("Pictures/Wallpapers")))
        .ok_or("No wallpaper directory configured")?;
    let mut rows = vec![Row::new(
        if live {
            "Browse static wallpapers"
        } else {
            "Browse live wallpapers"
        },
        Action::View(if live {
            View::Wallpaper
        } else {
            View::LiveWallpaper
        }),
    )
    .pinned()];
    let base = if live {
        root.join("live")
    } else {
        root.clone()
    };
    let mut matches = Vec::new();
    walk(&base, 10_000, |path, dir| {
        if dir || (!live && path.starts_with(root.join("live"))) {
            return;
        }
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if if live {
            matches!(ext.as_str(), "mp4" | "webm" | "mkv" | "gif")
        } else {
            matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp")
        } {
            matches.push(path.to_owned());
        }
    });
    matches.sort();
    for path in matches {
        let label = visible_text(&path.strip_prefix(&base).unwrap_or(&path).to_string_lossy());
        let mut args = vec![OsString::from("wallpaper")];
        if live {
            args.push("--video".into());
        }
        args.push(path.as_os_str().to_owned());
        let mut row = Row::new(label, Action::Command(command(devdots(), args)));
        row.preview = Some(path);
        rows.push(row);
    }
    if rows.len() == 1 {
        rows.push(info(format!(
            "No matches in {}",
            visible_text(&base.to_string_lossy())
        )));
    }
    Ok(rows)
}

pub(super) fn thumbnail(source: &super::PreviewSource, width: u16, height: u16) -> Thumbnail {
    let height = u32::from(height) * 2;
    let mut invocation = command("ffmpeg", ["-v", "error", "-nostdin"]);
    let scale = match source {
        super::PreviewSource::Wallpaper(path) => {
            invocation
                .args
                .extend(["-i".into(), path.as_os_str().into()]);
            format!("scale={width}:{height}:force_original_aspect_ratio=decrease")
        }
        super::PreviewSource::Clip { id, trashed } => {
            let Ok(payload) = clipboard::image_payload(*id, *trashed) else {
                return Vec::new();
            };
            // Each half-block packs two samples into one terminal cell.
            let sample_aspect = crossterm::terminal::window_size()
                .ok()
                .filter(|size| {
                    size.width > 0 && size.height > 0 && size.rows > 0 && size.columns > 0
                })
                .map_or(1.0, |size| {
                    2.0 * f64::from(size.width) * f64::from(size.rows)
                        / (f64::from(size.height) * f64::from(size.columns))
                });
            invocation.input = Some(payload);
            invocation.private = true;
            invocation.args.extend(
                [
                    "-protocol_whitelist",
                    "pipe",
                    "-max_pixels",
                    "64000000",
                    "-i",
                    "pipe:0",
                ]
                .map(OsString::from),
            );
            format!(
                "scale='clip(round({height}*dar/{sample_aspect}),1,{width})':\
                 'clip(round({width}*{sample_aspect}/dar),1,{height})'"
            )
        }
    };
    let scale = format!("{scale},pad={width}:{height}:(ow-iw)/2:(oh-ih)/2");
    invocation.args.extend(
        [
            OsStr::new("-frames:v"),
            OsStr::new("1"),
            OsStr::new("-vf"),
            OsStr::new(&scale),
            OsStr::new("-f"),
            OsStr::new("rawvideo"),
            OsStr::new("-pix_fmt"),
            OsStr::new("rgb24"),
            OsStr::new("-threads"),
            OsStr::new("1"),
            OsStr::new("pipe:1"),
        ]
        .map(OsString::from),
    );
    let Ok(rgb) = run(invocation) else {
        return Vec::new();
    };
    let stride = usize::from(width) * 3;
    rgb.chunks_exact(stride * 2)
        .map(|pair| {
            let (top, bottom) = pair.split_at(stride);
            let color = |pixel: &[u8]| Color::Rgb(pixel[0], pixel[1], pixel[2]);
            top.as_chunks::<3>()
                .0
                .iter()
                .zip(bottom.as_chunks::<3>().0)
                .map(|(top, bottom)| ('▀', color(top), color(bottom)))
                .collect()
        })
        .collect()
}

fn spotlight() -> Vec<Row> {
    let mut rows = vec![Row::new("Search the web for filter text", Action::SearchWeb).pinned()];
    let mut apps = Vec::new();
    let mut visited = HashSet::new();
    let roots = dirs::data_dir().into_iter().chain(
        env::split_paths(
            &env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
        )
        .collect::<Vec<_>>(),
    );
    for data in roots {
        walk(&data.join("applications"), 5000, |path, dir| {
            if dir || path.extension() != Some(OsStr::new("desktop")) {
                return;
            }
            let Some(id) = path.file_name() else {
                return;
            };
            if !visited.insert(id.to_owned()) {
                return;
            }
            let Ok(contents) = fs::read_to_string(path) else {
                return;
            };
            let Some(entry) = contents.split("[Desktop Entry]").nth(1) else {
                return;
            };
            let entry = entry
                .lines()
                .skip(1)
                .take_while(|line| !line.starts_with('['));
            let mut name = None;
            for line in entry {
                if matches!(line, "NoDisplay=true" | "Hidden=true") {
                    return;
                }
                if let Some(value) = line.strip_prefix("Name=") {
                    name = Some(value);
                }
            }
            if let Some(name) = name {
                apps.push(Row::new(
                    format!("App · {}", visible_text(name)),
                    Action::Open(command("gio", [OsStr::new("launch"), path.as_os_str()])),
                ));
            }
        });
    }
    apps.sort_by_cached_key(|row| row.label.to_lowercase());
    rows.extend(apps);
    if let Some(home) = dirs::home_dir() {
        walk(&home, 15_000, |path, dir| {
            let relative = path.strip_prefix(&home).unwrap_or(path);
            rows.push(Row::new(
                format!(
                    "{} · {}",
                    if dir { "Folder" } else { "File" },
                    visible_text(&relative.to_string_lossy())
                ),
                Action::Open(command("xdg-open", [path.as_os_str()])),
            ));
        });
    }
    rows
}

pub(super) fn search_web(filter: &str) -> Result<(), String> {
    if filter.trim().is_empty() {
        return Err("Type a search query first".into());
    }
    let mut url = String::from("https://www.google.com/search?q=");
    for byte in filter.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            url.push(char::from(byte));
        } else {
            use std::fmt::Write;
            let _ = write!(url, "%{byte:02X}");
        }
    }
    open(command("xdg-open", [url]))
}

pub(super) fn rows(view: View) -> PanelResult {
    match view {
        View::Wifi => wifi(),
        View::Bluetooth => bluetooth(),
        View::Clipboard
        | View::ClipboardDelete
        | View::ClipboardWipe
        | View::ClipboardPinned
        | View::ClipboardTrash => clipboard::rows(view),
        View::Audio => audio(),
        View::Brightness => brightness(),
        View::Profile => profiles(),
        View::Spotlight => Ok(spotlight()),
        View::Wallpaper | View::LiveWallpaper => wallpapers(view == View::LiveWallpaper),
        View::Power => Ok(vec![
            Row::new(
                "Lock session",
                Action::Open(command("hyprlock", [] as [&str; 0])),
            ),
            Row::new(
                "Log out of Hyprland",
                Action::Confirm(command(
                    devdots().with_file_name("hyprlogout"),
                    [] as [&str; 0],
                )),
            ),
            confirm("Suspend", "systemctl", &["suspend"]),
            confirm("Restart", "systemctl", &["reboot"]),
            confirm("Shut down", "systemctl", &["poweroff"]),
        ]),
        View::Menu => {
            let mut rows: Vec<_> = [
                ("Settings", "config"),
                ("App Launcher", "app-shelf"),
                ("File and Image Shelf", "shelf"),
                ("Notifications", "notifications"),
            ]
            .into_iter()
            .map(|(name, arg)| Row::new(name, Action::Open(command(devdots(), [arg]))))
            .collect();
            rows.extend(
                [
                    View::Wifi,
                    View::Bluetooth,
                    View::Clipboard,
                    View::Audio,
                    View::Brightness,
                    View::Profile,
                    View::Wallpaper,
                    View::Power,
                    View::Spotlight,
                ]
                .into_iter()
                .map(|view| Row::new(view.title(), Action::View(view))),
            );
            rows.push(Row::new(
                "System monitor",
                Action::Open(command(devdots(), ["system", "monitor"])),
            ));
            Ok(rows)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nmcli_delimiters_inside_ssids_are_literal() {
        assert_eq!(
            nm_fields(r"*:Cafe\: hall\\west:71:WPA2"),
            ["*", "Cafe: hall\\west", "71", "WPA2"]
        );
    }

    #[test]
    fn recognizes_only_device_records() {
        let text = "Controller 00:A1 USB\nDevice 11:22:33:44:55:66 Silent Headphones\n";
        assert_eq!(
            bluetooth_devices(text).collect::<Vec<_>>(),
            [("11:22:33:44:55:66", "Silent Headphones")]
        );
    }
}
