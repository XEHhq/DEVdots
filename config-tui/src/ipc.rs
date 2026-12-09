use crate::ipc_socket_path;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc::Sender;
use std::thread;

#[derive(Debug, Clone)]
pub enum IpcMessage {
    Toggle,
    Show,
    Hide,
    ReloadStyle,
    SetTheme(String),
    Refresh,
    AddImage(String),
    AddShortcut(String),
}

pub fn send_command(cmd: &str) -> Result<String, std::io::Error> {
    let socket_path = ipc_socket_path();
    let mut stream = UnixStream::connect(socket_path)?;
    writeln!(stream, "{}", cmd)?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader.read_line(&mut response)?;
    Ok(response.trim().to_string())
}

#[allow(dead_code)]
pub fn is_running() -> bool {
    let socket_path = ipc_socket_path();
    if !socket_path.exists() {
        return false;
    }
    match UnixStream::connect(socket_path) {
        Ok(mut stream) => {
            let _ = writeln!(stream, "ping").ok();
            let _ = stream.flush().ok();
            true
        }
        Err(_) => {
            let _ = fs::remove_file(ipc_socket_path()).ok();
            false
        }
    }
}

pub fn start_server(sender: Sender<IpcMessage>) -> Result<(), std::io::Error> {
    let socket_path = ipc_socket_path();
    if socket_path.exists() {
        let _ = fs::remove_file(&socket_path).ok();
    }

    let listener = UnixListener::bind(&socket_path)?;

    thread::spawn(move || {
        for mut stream in listener.incoming().filter_map(Result::ok) {
            if let Ok(stream_clone) = stream.try_clone() {
                let mut reader = BufReader::new(stream_clone);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok() {
                    let trimmed = line.trim();
                    let response = match trimmed {
                        "ping" => "pong\n".to_string(),
                        "toggle" => {
                            let _ = sender.send(IpcMessage::Toggle).ok();
                            "ok\n".to_string()
                        }
                        "show" => {
                            let _ = sender.send(IpcMessage::Show).ok();
                            "ok\n".to_string()
                        }
                        "hide" => {
                            let _ = sender.send(IpcMessage::Hide).ok();
                            "ok\n".to_string()
                        }
                        "reload-style" => {
                            let _ = sender.send(IpcMessage::ReloadStyle).ok();
                            "ok\n".to_string()
                        }
                        s if s.starts_with("set-theme ") => {
                            let theme = s.trim_start_matches("set-theme ").trim().to_string();
                            let _ = sender.send(IpcMessage::SetTheme(theme)).ok();
                            "ok\n".to_string()
                        }
                        s if s.starts_with("theme ") => {
                            let theme = s.trim_start_matches("theme ").trim().to_string();
                            let _ = sender.send(IpcMessage::SetTheme(theme)).ok();
                            "ok\n".to_string()
                        }
                        "refresh" => {
                            let _ = sender.send(IpcMessage::Refresh).ok();
                            "ok\n".to_string()
                        }
                        s if s.starts_with("add-image ") => {
                            let path = s.trim_start_matches("add-image ").trim().to_string();
                            let _ = sender.send(IpcMessage::AddImage(path)).ok();
                            "ok\n".to_string()
                        }
                        s if s.starts_with("add-shortcut ") => {
                            let path = s.trim_start_matches("add-shortcut ").trim().to_string();
                            let _ = sender.send(IpcMessage::AddShortcut(path)).ok();
                            "ok\n".to_string()
                        }
                        _ => "unknown\n".to_string(),
                    };
                    let _ = stream.write_all(response.as_bytes()).ok();
                }
            }
        }
    });

    Ok(())
}
