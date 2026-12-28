use quickshelf::{plugin::Plugin, App};
use std::{
    env,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    thread,
    time::Duration,
};

struct PopupClose {
    socket: PathBuf,
    kitty_pid: u32,
}

impl PopupClose {
    fn from_env() -> Option<Self> {
        let kitty_pid = env::var("KITTY_PID").ok()?.parse::<u32>().ok()?;
        let socket = PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?)
            .join("hypr")
            .join(env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?)
            .join(".socket.sock");
        Some(Self { socket, kitty_pid })
    }

    fn duration(&self) -> io::Result<Duration> {
        let mut socket = UnixStream::connect(&self.socket)?;
        let timeout = Some(Duration::from_millis(200));
        socket.set_read_timeout(timeout)?;
        socket.set_write_timeout(timeout)?;
        write!(
            socket,
            "/repl require('popup-close').for_pid({})",
            self.kitty_pid
        )?;
        let mut response = String::new();
        socket.take(64).read_to_string(&mut response)?;
        let millis = response.trim().parse::<u64>().unwrap_or_default();
        // Give the compositor one last frame before QuickShelf clears the terminal.
        Ok(match millis {
            1..=600 => Duration::from_millis(millis + 50),
            _ => Duration::ZERO,
        })
    }
}

impl Plugin for PopupClose {
    fn name(&self) -> &str {
        "devdots-popup-close"
    }

    fn on_stop(&mut self) -> io::Result<()> {
        if let Ok(duration) = self.duration() {
            thread::sleep(duration);
        }
        Ok(())
    }
}

pub fn run_popup(mut app: App) -> io::Result<()> {
    if let Some(close) = PopupClose::from_env() {
        app.add_plugin(Box::new(close));
    }
    app.run()
}
