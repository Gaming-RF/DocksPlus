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
        // Wait for another daemon starting at the same moment instead of failing with "database is locked".
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        // Switching to WAL wants an exclusive lock and may report busy without waiting: retry for up to 5 s.
        let mut tries = 0;
        while let Err(e) = db.pragma_update(None, "journal_mode", "WAL") {
            let busy = matches!(&e, rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::DatabaseBusy);
            tries += 1;
            if !busy || tries > 100 {
                return Err(e.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        db.pragma_update(None, "synchronous", "NORMAL")?;
        // Each migration and its version bump commit together, under a write lock taken before the version is read:
        // two daemons starting at once (D-Bus activation racing a manual start) or a crash mid-way never re-run one.
        loop {
            db.execute_batch("BEGIN IMMEDIATE")?;
            let applied: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
            let Some(sql) = MIGRATIONS.get(applied) else {
                db.execute_batch("COMMIT")?;
                break;
            };
            let step = db
                .execute_batch(sql)
                .and_then(|_| db.pragma_update(None, "user_version", applied + 1));
            if let Err(e) = step {
                let _ = db.execute_batch("ROLLBACK");
                return Err(e.into());
            }
            db.execute_batch("COMMIT")?;
        }
        Ok(Store { db })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_opens_at_once_migrate_once() {
        let dir = std::env::temp_dir().join(format!("dp-store-{}", std::process::id()));
        let path = dir.join("core.sqlite");
        let p2 = path.clone();
        let other = std::thread::spawn(move || Store::open(&p2).map(|_| ()));
        let mine = Store::open(&path).map(|_| ());
        assert!(mine.is_ok(), "{mine:?}");
        assert!(other.join().unwrap().is_ok());
        let again = Store::open(&path).unwrap();
        let v: usize = again
            .db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, MIGRATIONS.len());
        let _ = std::fs::remove_dir_all(dir);
    }
}
