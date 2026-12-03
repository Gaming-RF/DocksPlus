//! Usage object: one stretch of time an app had focus (screen time), and its table; kept 30 days, local only.

use rusqlite::{params, Connection, Row};
use serde::Serialize;

use crate::error::Error;

/// Older stretches are deleted when a new one is written.
pub const KEEP_MS: i64 = 30 * 86_400_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Usage {
    pub app_id: String,
    pub name: String,
    /// Category id from catalog/app-categories.toml ("other" when none matches).
    pub category: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

pub(crate) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS usage (
    app_id TEXT NOT NULL, name TEXT NOT NULL, category TEXT NOT NULL,
    start_ms INTEGER NOT NULL, end_ms INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS usage_end ON usage(end_ms)";

fn from_row(r: &Row) -> rusqlite::Result<Usage> {
    Ok(Usage {
        app_id: r.get(0)?,
        name: r.get(1)?,
        category: r.get(2)?,
        start_ms: r.get(3)?,
        end_ms: r.get(4)?,
    })
}

pub(crate) fn add(db: &Connection, u: &Usage) -> Result<(), Error> {
    db.execute(
        "INSERT INTO usage (app_id, name, category, start_ms, end_ms) VALUES (?1,?2,?3,?4,?5)",
        params![u.app_id, u.name, u.category, u.start_ms, u.end_ms],
    )?;
    db.execute("DELETE FROM usage WHERE end_ms < ?1", [u.end_ms - KEEP_MS])?;
    Ok(())
}

/// Stretches that end after `since_ms`, oldest first.
pub(crate) fn since(db: &Connection, since_ms: i64) -> Result<Vec<Usage>, Error> {
    let mut st = db.prepare(
        "SELECT app_id, name, category, start_ms, end_ms FROM usage WHERE end_ms > ?1 ORDER BY start_ms",
    )?;
    let rows = st.query_map([since_ms], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn clear(db: &Connection) -> Result<(), Error> {
    db.execute("DELETE FROM usage", [])?;
    Ok(())
}
