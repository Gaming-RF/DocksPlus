//! Pinboard object: a named, coloured group of pinned clipboard items (shared with Island) and its table.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::Error;

/// Matches `type.Pinboard` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pinboard {
    pub id: String,
    pub name: String,
    pub colour: String,
    pub symbol: String,
}

/// Always there, so "pin" works with one click; cannot be deleted.
pub const DEFAULT: &str = "pinned";

pub(crate) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS pinboard (
    id TEXT PRIMARY KEY, name TEXT NOT NULL, colour TEXT NOT NULL, symbol TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL);
INSERT OR IGNORE INTO pinboard VALUES ('pinned', 'Pinned', '#f2a33a', 'pin', 0)";

pub(crate) fn create(db: &Connection, p: &Pinboard, now: i64) -> Result<(), Error> {
    db.execute(
        "INSERT INTO pinboard (id, name, colour, symbol, created_at_ms) VALUES (?1,?2,?3,?4,?5)",
        params![p.id, p.name, p.colour, p.symbol, now],
    )?;
    Ok(())
}

pub(crate) fn exists(db: &Connection, id: &str) -> Result<bool, Error> {
    Ok(db
        .query_row("SELECT 1 FROM pinboard WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

pub(crate) fn list(db: &Connection) -> Result<Vec<Pinboard>, Error> {
    let mut st =
        db.prepare("SELECT id, name, colour, symbol FROM pinboard ORDER BY created_at_ms, id")?;
    let rows = st.query_map([], |r| {
        Ok(Pinboard {
            id: r.get(0)?,
            name: r.get(1)?,
            colour: r.get(2)?,
            symbol: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn delete(db: &Connection, id: &str) -> Result<(), Error> {
    if db.execute("DELETE FROM pinboard WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound(format!("pinboard {id}")));
    }
    Ok(())
}
