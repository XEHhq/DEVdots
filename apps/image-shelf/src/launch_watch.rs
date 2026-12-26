//! Watch for the launched application's window on Hyprland.

use serde::Deserialize;
use std::{
    collections::HashSet,
    env, fs,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Client {
    address: String,
    pid: u32,
    class: String,
    initial_class: String,
    mapped: bool,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            address: String::new(),
            pid: 0,
            class: String::new(),
            initial_class: String::new(),
            mapped: true,
        }
    }
}

pub struct LaunchWatch {
    socket: PathBuf,
    before: HashSet<String>,
    active_before: String,
}

impl LaunchWatch {
    pub fn start() -> Option<Self> {
        let socket = PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?)
            .join("hypr")
            .join(env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?)
            .join(".socket.sock");
        let clients = query::<Vec<Client>>(&socket, "j/clients").ok()?;
        let active_before = query::<Client>(&socket, "j/activewindow")
            .ok()
            .map_or_else(String::new, |client| client.address);
        Some(Self {
            socket,
            before: clients
                .into_iter()
                .filter(|client| client.mapped)
                .map(|client| client.address)
                .collect(),
            active_before,
        })
    }

    pub fn wait(self, session: u32, classes: &[String]) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            let Ok(clients) = query::<Vec<Client>>(&self.socket, "j/clients") else {
                return;
            };
            let mut existing = Vec::new();
            for client in clients.iter().filter(|client| client.mapped) {
                let class_matches = classes.iter().any(|class| {
                    class.eq_ignore_ascii_case(&client.class)
                        || class.eq_ignore_ascii_case(&client.initial_class)
                });
                if !self.before.contains(&client.address) {
                    if class_matches || process_session(client.pid) == Some(session) {
                        return;
                    }
                } else if class_matches && client.address != self.active_before {
                    existing.push(&client.address);
                }
            }
            if !existing.is_empty()
                && query::<Client>(&self.socket, "j/activewindow")
                    .is_ok_and(|active| existing.contains(&&active.address))
            {
                return;
            }
            thread::sleep(Duration::from_millis(150));
        }
    }
}

fn query<T: serde::de::DeserializeOwned>(socket: &Path, request: &str) -> io::Result<T> {
    let mut stream = UnixStream::connect(socket)?;
    let timeout = Some(Duration::from_millis(250));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    stream.write_all(request.as_bytes())?;
    let mut response = Vec::new();
    stream.take(4 * 1024 * 1024).read_to_end(&mut response)?;
    serde_json::from_slice(&response).map_err(io::Error::other)
}

fn process_session(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(") ")?
        .1
        .split_whitespace()
        .nth(3)?
        .parse()
        .ok()
}
