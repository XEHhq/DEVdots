//! Persistent clipboard history. Wayland capture and the panel share this store.
use super::{backend, Action, PanelResult, Row, View};
use crate::settings::UserConfig;
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    fs::DirBuilder,
    io::{self, Read},
    os::unix::fs::DirBuilderExt,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_LEGACY_IMPORT: usize = 750;

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Copy(i64),
    Pin(i64, bool),
    Trash(i64),
    Restore(i64),
    Purge(i64),
    ClearHistory,
    EmptyTrash,
}

fn failure(_: rusqlite::Error) -> io::Error {
    // Avoid leaking clipboard contents in backend diagnostics.
    io::Error::other("Could not access the clipboard database")
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn connect(dir: &Path) -> io::Result<Connection> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let connection = Connection::open(dir.join("history.sqlite3")).map_err(failure)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(failure)?;
    connection
        .execute_batch(
            "PRAGMA secure_delete = ON;
         CREATE TABLE IF NOT EXISTS clips (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             payload BLOB NOT NULL,
             kind TEXT NOT NULL,
             preview TEXT NOT NULL,
             touched INTEGER NOT NULL,
             pinned INTEGER NOT NULL DEFAULT 0,
             deleted INTEGER
         );
         CREATE TABLE IF NOT EXISTS imported (id INTEGER PRIMARY KEY);",
        )
        .map_err(failure)?;
    Ok(connection)
}

fn open() -> io::Result<Connection> {
    let dir = dirs::state_dir().ok_or_else(|| io::Error::other("No clipboard state directory"))?;
    connect(&dir.join("devdots/clipboard"))
}

fn preview(payload: &[u8], kind: &str) -> String {
    if kind == "image" {
        return format!("Image · {} KiB", payload.len().div_ceil(1024));
    }
    let text = String::from_utf8_lossy(payload);
    let preview = text
        .split_whitespace()
        .flat_map(|word| word.chars().chain([' ']))
        .filter(|character| !character.is_control())
        .take(200)
        .collect::<String>();
    if preview.trim().is_empty() {
        "Blank text".into()
    } else {
        preview.trim_end().into()
    }
}

fn insert(connection: &Connection, payload: &[u8], kind: &str, at: i64) -> rusqlite::Result<()> {
    let seen = connection
        .query_row(
            "SELECT id FROM clips WHERE deleted IS NULL AND kind = ?1 AND payload = ?2 LIMIT 1",
            params![kind, payload],
            |row| row.get::<_, i64>(0),
        )
        .optional()?;
    if let Some(id) = seen {
        connection.execute(
            "UPDATE clips SET touched = max(touched, ?1) WHERE id = ?2",
            params![at, id],
        )?;
    } else {
        connection.execute(
            "INSERT INTO clips (payload, kind, preview, touched) VALUES (?1, ?2, ?3, ?4)",
            params![payload, kind, preview(payload, kind), at],
        )?;
    }
    Ok(())
}

fn retain(connection: &Connection, at: i64, days: i64) -> rusqlite::Result<()> {
    if days > 0 {
        connection.execute("DELETE FROM clips WHERE deleted <= ?1", [at - days * 86400])?;
    }
    Ok(())
}

fn retention_days() -> io::Result<i64> {
    let config = UserConfig::load()?;
    let index = config.key_index("clipboard_trash_days")?;
    Ok(config.values()[index]
        .parse::<i64>()
        .unwrap_or(30)
        .clamp(0, 3650))
}

pub(crate) fn cleanup() -> io::Result<()> {
    retain(&open()?, now(), retention_days()?).map_err(failure)
}

pub(crate) fn capture(kind: &str) -> io::Result<()> {
    if !matches!(kind, "text" | "image") {
        return Err(io::Error::other("Invalid clipboard capture type"));
    }
    if std::env::var("CLIPBOARD_STATE").is_ok_and(|state| state != "data") {
        return Ok(());
    }
    let mut payload = Vec::new();
    io::stdin()
        .take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut payload)?;
    if !payload.is_empty() && payload.len() <= MAX_BYTES {
        add(&payload, kind)?;
    }
    Ok(())
}

pub(super) fn add(payload: &[u8], kind: &str) -> io::Result<()> {
    if payload.is_empty() || payload.len() > MAX_BYTES {
        return Err(io::Error::other(
            "Clipboard entries must be between 1 byte and 8 MiB",
        ));
    }
    let mut connection = open()?;
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(failure)?;
    let at = now();
    insert(&transaction, payload, kind, at).map_err(failure)?;
    transaction.commit().map_err(failure)
}

fn import_history(connection: &mut Connection) -> io::Result<()> {
    let Some(entries) = backend::old_clips() else {
        return Ok(());
    };
    // Import the newest entries only, oldest first so their order is preserved.
    for (id, line) in entries.iter().take(MAX_LEGACY_IMPORT).rev() {
        let imported = connection
            .query_row("SELECT 1 FROM imported WHERE id = ?1", [id], |_| Ok(()))
            .optional()
            .map_err(failure)?;
        if imported.is_some() {
            continue;
        }
        let Ok(payload) = backend::decode_clip(line) else {
            continue;
        };
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(failure)?;
        if transaction
            .execute("INSERT OR IGNORE INTO imported VALUES (?1)", [id])
            .map_err(failure)?
            == 1
            && !payload.is_empty()
            && payload.len() <= MAX_BYTES
        {
            let kind = if std::str::from_utf8(&payload).is_ok() {
                "text"
            } else {
                "image"
            };
            // Newly captured clips remain above migrated history.
            insert(&transaction, &payload, kind, *id).map_err(failure)?;
        }
        transaction.commit().map_err(failure)?;
    }
    Ok(())
}

pub(super) fn rows(view: View) -> PanelResult {
    let load = || -> io::Result<Vec<Row>> {
        let mut connection = open()?;
        retain(&connection, now(), retention_days()?).map_err(failure)?;
        import_history(&mut connection)?;
        if view == View::ClipboardWipe {
            return Ok(vec![Row::new(
                "Move all history (including pins) to Trash",
                Action::Clip(Operation::ClearHistory),
            )]);
        }
        let condition = match view {
            View::ClipboardTrash => "deleted IS NOT NULL",
            View::ClipboardPinned => "deleted IS NULL AND pinned",
            _ => "deleted IS NULL",
        };
        let mut statement = connection
            .prepare(&format!(
                "SELECT id, preview, pinned, deleted, kind = 'image' FROM clips WHERE {condition}
             ORDER BY pinned DESC, COALESCE(deleted, touched) DESC, id DESC"
            ))
            .map_err(failure)?;
        let rows = statement
            .query_map([], |row| {
                let id = row.get(0)?;
                let preview: String = row.get(1)?;
                let pinned: bool = row.get(2)?;
                let deleted: Option<i64> = row.get(3)?;
                let operation = match view {
                    View::ClipboardDelete => Operation::Trash(id),
                    View::ClipboardTrash => Operation::Restore(id),
                    _ => Operation::Copy(id),
                };
                let mut item = Row::new(
                    format!("{}{preview}", if pinned { "★  " } else { "" }),
                    Action::Clip(operation),
                );
                item.clip = Some(ClipRow {
                    id,
                    pinned,
                    trashed: deleted.is_some(),
                    image: row.get(4)?,
                });
                Ok(item)
            })
            .map_err(failure)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(failure)
    };
    load().map_err(|error| error.to_string())
}

#[derive(Clone, Copy)]
pub(super) struct ClipRow {
    pub id: i64,
    pub pinned: bool,
    pub trashed: bool,
    pub image: bool,
}

pub(super) fn image_payload(id: i64, trashed: bool) -> io::Result<Vec<u8>> {
    open()?
        .query_row(
            "SELECT payload FROM clips WHERE id = ?1 AND (deleted IS NOT NULL) = ?2
             AND kind = 'image' AND length(payload) <= ?3",
            params![id, trashed, MAX_BYTES as i64],
            |row| row.get(0),
        )
        .map_err(failure)
}

pub(super) fn execute(operation: Operation) -> Result<bool, String> {
    let change = || -> io::Result<bool> {
        let connection = open()?;
        let at = now();
        let changed = match operation {
            Operation::Copy(id) => {
                let (payload, kind): (Vec<u8>, String) = connection.query_row(
                    "SELECT payload, kind FROM clips WHERE id = ?1 AND deleted IS NULL",
                    [id], |row| Ok((row.get(0)?, row.get(1)?))
                ).optional().map_err(failure)?.ok_or_else(|| io::Error::other("Entry is no longer in History"))?;
                backend::copy_clip(payload, &kind).map_err(io::Error::other)?;
                return Ok(true);
            }
            Operation::Pin(id, value) =>
                connection.execute("UPDATE clips SET pinned = ?1 WHERE id = ?2 AND deleted IS NULL", params![value, id]),
            Operation::Trash(id) =>
                connection.execute("UPDATE clips SET deleted = ?1 WHERE id = ?2 AND deleted IS NULL", params![at, id]),
            Operation::Restore(id) =>
                connection.execute("UPDATE clips SET deleted = NULL, touched = ?1 WHERE id = ?2 AND deleted IS NOT NULL", params![at, id]),
            Operation::Purge(id) =>
                connection.execute("DELETE FROM clips WHERE id = ?1 AND deleted IS NOT NULL", [id]),
            Operation::ClearHistory => {
                connection.execute("UPDATE clips SET deleted = ?1 WHERE deleted IS NULL", [at]).map_err(failure)?;
                return Ok(false);
            }
            Operation::EmptyTrash => {
                connection.execute("DELETE FROM clips WHERE deleted IS NOT NULL", []).map_err(failure)?;
                return Ok(false);
            }
        }.map_err(failure)?;
        if changed == 0 {
            return Err(io::Error::other(
                "Clipboard entry changed in another window. Refresh and try again.",
            ));
        }
        Ok(false)
    };
    change().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_preserves_pins_and_retention_leaves_active_history() {
        // Exercise the on-disk schema through the same initializer.
        let dir =
            std::env::temp_dir().join(format!("devdots-clipboard-unit-{}", std::process::id()));
        let connection = connect(&dir).unwrap();
        insert(&connection, b"pinned", "text", 1).unwrap();
        connection
            .execute("UPDATE clips SET pinned = 1", [])
            .unwrap();
        insert(&connection, b"pinned", "text", 2).unwrap();
        insert(&connection, b"old", "text", 1).unwrap();
        connection
            .execute("UPDATE clips SET deleted = 1 WHERE NOT pinned", [])
            .unwrap();
        retain(&connection, 172800, 0).unwrap();
        assert_eq!(
            connection
                .query_row("SELECT COUNT(*) FROM clips", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            2
        );
        retain(&connection, 172800, 1).unwrap();
        assert_eq!(
            connection
                .query_row("SELECT touched FROM clips WHERE pinned", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            connection
                .query_row("SELECT COUNT(*) FROM clips", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        drop(connection);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
