use std::{collections::BTreeSet, fs, io, path::Path};

use crate::settings::invalid;

#[derive(Clone)]
pub struct Binding {
    pub key: String,
    pub label: String,
    pub chord: String,
    pub resize_scope: bool,
}

pub fn load(directory: &Path) -> io::Result<Vec<Binding>> {
    let source = match fs::read_to_string(directory.join("hypr/keybinds.lua")) {
        Ok(source) => source,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            include_str!("../../../hypr/keybinds.lua").to_owned()
        }
        Err(error) => return Err(error),
    };
    parse(&source)
}

fn parse(source: &str) -> io::Result<Vec<Binding>> {
    let mut bindings = Vec::new();
    let mut keys = BTreeSet::new();
    for line in source.lines().map(str::trim_start) {
        let (resize_scope, arguments) = if let Some(arguments) = line.strip_prefix("bind_resize(") {
            (true, arguments)
        } else if let Some(arguments) = line.strip_prefix("bind(") {
            (false, arguments)
        } else {
            continue;
        };
        let mut literals = arguments.split('"').skip(1).step_by(2);
        let (Some(id), Some(label), Some(chord)) =
            (literals.next(), literals.next(), literals.next())
        else {
            return Err(invalid(
                "Invalid editable bind declaration in hypr/keybinds.lua",
            ));
        };
        if !id.starts_with("BIND_")
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
            || !keys.insert(id)
        {
            return Err(invalid(format!(
                "Invalid or duplicate editable shortcut ID: {id}"
            )));
        }
        bindings.push(Binding {
            key: id.to_ascii_lowercase(),
            label: label.to_owned(),
            chord: chord.to_owned(),
            resize_scope,
        });
    }
    Ok(bindings)
}

pub fn captured_chord(key: &quickshelf::event::KeyCodeEvent) -> Option<String> {
    use quickshelf::event::KeyEventCode as Code;
    let name = match key.code {
        Code::Char(' ') => "space".into(),
        Code::Char(c) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase().to_string(),
        Code::F(n) => format!("F{n}"),
        Code::Enter => "Return".into(),
        Code::Backspace => "BackSpace".into(),
        Code::Tab | Code::BackTab => "Tab".into(),
        Code::Left => "Left".into(),
        Code::Right => "Right".into(),
        Code::Up => "Up".into(),
        Code::Down => "Down".into(),
        Code::Home => "Home".into(),
        Code::End => "End".into(),
        Code::PageUp => "Page_Up".into(),
        Code::PageDown => "Page_Down".into(),
        Code::Delete => "Delete".into(),
        Code::Insert => "Insert".into(),
        _ => return None,
    };
    let mut chord = Vec::new();
    for (active, modifier) in [
        (key.modifiers.super_key, "SUPER"),
        (key.modifiers.ctrl, "CTRL"),
        (key.modifiers.alt, "ALT"),
        (key.modifiers.shift || key.code == Code::BackTab, "SHIFT"),
    ] {
        if active {
            chord.push(modifier);
        }
    }
    chord.push(&name);
    Some(chord.join(" + "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_editable_keyboard_mouse_and_resize_shortcuts_without_executing_lua() {
        let source = r#"
            bind("BIND_WORKSPACE_1", "Workspace 1", "SUPER + 1", hl.dsp.focus({workspace=1}))
            bind("BIND_MOVE", "Drag", "SUPER + mouse:272", hl.dsp.window.drag())
            bind_resize("BIND_RESIZE_EXIT", "Resize exit", "Escape", hl.dsp.submap("reset"))
        "#;
        let result = parse(source).unwrap();
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].key, "bind_workspace_1");
        assert_eq!(result[1].chord, "SUPER + mouse:272");
        assert!(result[2].resize_scope);
    }
}
