//! Note object: a Markdown quick note (Island Notes tab, later Dock and Widgets) and its table.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::Error;

/// Matches `type.Note` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub body: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

/// Notes are typed by hand; this bounds a runaway paste.
pub const MAX_BODY_BYTES: usize = 256 * 1024;

pub(crate) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS note (
    id TEXT PRIMARY KEY, body TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS note_updated ON note(updated_at_ms)";

fn from_row(r: &Row) -> rusqlite::Result<Note> {
    Ok(Note {
        id: r.get(0)?,
        body: r.get(1)?,
        created_at_ms: r.get(2)?,
        updated_at_ms: r.get(3)?,
    })
}

const COLS: &str = "id, body, created_at_ms, updated_at_ms";

pub(crate) fn save(db: &Connection, n: &Note) -> Result<(), Error> {
    db.execute(
        "INSERT INTO note (id, body, created_at_ms, updated_at_ms) VALUES (?1,?2,?3,?4)
         ON CONFLICT(id) DO UPDATE SET body = excluded.body, updated_at_ms = excluded.updated_at_ms",
        params![n.id, n.body, n.created_at_ms, n.updated_at_ms],
    )?;
    Ok(())
}

pub(crate) fn get(db: &Connection, id: &str) -> Result<Note, Error> {
    db.query_row(
        &format!("SELECT {COLS} FROM note WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| Error::NotFound(format!("note {id}")))
}

pub(crate) fn list(db: &Connection) -> Result<Vec<Note>, Error> {
    let mut st = db.prepare(&format!(
        "SELECT {COLS} FROM note ORDER BY updated_at_ms DESC, id"
    ))?;
    let rows = st.query_map([], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn delete(db: &Connection, id: &str) -> Result<(), Error> {
    if db.execute("DELETE FROM note WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound(format!("note {id}")));
    }
    Ok(())
}
