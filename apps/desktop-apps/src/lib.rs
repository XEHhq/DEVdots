//! Installed desktop applications shared by the DEVdots launcher and settings picker.
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
};

pub struct DesktopApp {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub startup_class: Option<String>,
    pub icon: Option<String>,
    pub categories: Vec<String>,
    pub mime_types: Vec<String>,
}

pub fn data_roots() -> Vec<PathBuf> {
    let system =
        env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs::data_dir()
        .into_iter()
        .chain(env::split_paths(&system))
        .collect()
}

pub fn installed(roots: &[PathBuf]) -> Vec<DesktopApp> {
    let mut apps = Vec::new();
    let mut seen = BTreeSet::new();
    for dir in roots {
        let root = dir.join("applications");
        visit(&root, &root, &mut seen, &mut apps);
    }
    apps.sort_by_cached_key(|app| app.name.to_lowercase());
    apps
}

fn visit(root: &Path, dir: &Path, seen: &mut BTreeSet<String>, apps: &mut Vec<DesktopApp>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            visit(root, &path, seen, apps);
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
            continue;
        }
        let Some(relative) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
            continue;
        };
        let id = relative.replace('/', "-");
        if !seen.insert(id.clone()) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let fields: BTreeMap<_, _> = text
            .lines()
            .skip_while(|line| line.trim() != "[Desktop Entry]")
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .filter_map(|line| line.split_once('='))
            .collect();
        if fields.get("Type") != Some(&"Application")
            || fields.get("Hidden") == Some(&"true")
            || fields.get("NoDisplay") == Some(&"true")
        {
            continue;
        }
        let Some(name) = fields.get("Name") else {
            continue;
        };
        let list = |key| {
            fields
                .get(key)
                .into_iter()
                .flat_map(|value| value.split(';'))
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect()
        };
        apps.push(DesktopApp {
            id,
            name: name.chars().filter(|ch| !ch.is_control()).collect(),
            path,
            startup_class: fields
                .get("StartupWMClass")
                .map(|value| value.trim().to_owned()),
            icon: fields.get("Icon").map(|value| value.trim().to_owned()),
            categories: list("Categories"),
            mime_types: list("MimeType"),
        });
    }
}
