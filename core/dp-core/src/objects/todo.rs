//! To-do object: a short shared list (Widgets, Dock, CLI) and its table; done items stay until cleared.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::Error;

/// Matches `type.TodoItem` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TodoItem {
    pub id: String,
    pub text: String,
    pub done: bool,
    pub created_at_ms: i64,
    pub done_at_ms: Option<i64>,
}

pub const MAX_TEXT: usize = 500;
pub const MAX_ITEMS: usize = 500;

pub(crate) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS todo (
    id TEXT PRIMARY KEY, text TEXT NOT NULL, done INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL, done_at_ms INTEGER)";

const COLS: &str = "id, text, done, created_at_ms, done_at_ms";

fn from_row(r: &Row) -> rusqlite::Result<TodoItem> {
    Ok(TodoItem {
        id: r.get(0)?,
        text: r.get(1)?,
        done: r.get::<_, i64>(2)? != 0,
        created_at_ms: r.get(3)?,
        done_at_ms: r.get(4)?,
    })
}

pub(crate) fn save(db: &Connection, t: &TodoItem) -> Result<(), Error> {
    db.execute(
        "INSERT INTO todo (id, text, done, created_at_ms, done_at_ms) VALUES (?1,?2,?3,?4,?5)
         ON CONFLICT(id) DO UPDATE SET text = excluded.text, done = excluded.done, done_at_ms = excluded.done_at_ms",
        params![t.id, t.text, t.done as i64, t.created_at_ms, t.done_at_ms],
    )?;
    Ok(())
}

pub(crate) fn get(db: &Connection, id: &str) -> Result<TodoItem, Error> {
    db.query_row(
        &format!("SELECT {COLS} FROM todo WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| Error::NotFound(format!("to-do {id}")))
}

/// Open items first (oldest first, in the order they were added), then done ones (latest first).
pub(crate) fn list(db: &Connection) -> Result<Vec<TodoItem>, Error> {
    let mut st = db.prepare(&format!(
        "SELECT {COLS} FROM todo ORDER BY done, CASE WHEN done = 0 THEN created_at_ms ELSE -done_at_ms END, id"
    ))?;
    let rows = st.query_map([], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn delete(db: &Connection, id: &str) -> Result<bool, Error> {
    Ok(db.execute("DELETE FROM todo WHERE id = ?1", [id])? > 0)
}

pub(crate) fn clear_done(db: &Connection) -> Result<usize, Error> {
    Ok(db.execute("DELETE FROM todo WHERE done = 1", [])?)
}

pub(crate) fn count(db: &Connection) -> Result<usize, Error> {
    Ok(db.query_row("SELECT COUNT(*) FROM todo", [], |r| r.get::<_, i64>(0))? as usize)
}
