//! SQLite store (WAL, one file per user): opens the db and runs schema migrations.

use std::path::Path;

use rusqlite::Connection;

use crate::error::Error;
use crate::objects::{clip_item, note, pinboard, timer, todo, usage};

/// Each entry is one migration; append only, never edit a shipped one.
const MIGRATIONS: &[&str] = &[
    timer::SCHEMA,
    clip_item::SCHEMA,
    pinboard::SCHEMA,
    note::SCHEMA,
    todo::SCHEMA,
    usage::SCHEMA,
    clip_item::HTML_COLUMN,
];

pub struct Store {
    pub(crate) db: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, Error> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self, Error> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(db: Connection) -> Result<Self, Error> {
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        let applied: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
            db.execute_batch(sql)?;
            db.pragma_update(None, "user_version", i + 1)?;
        }
        Ok(Store { db })
    }
}
