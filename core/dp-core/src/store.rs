//! SQLite store (WAL, one file per user): opens the db and runs schema migrations.

use std::path::Path;

use rusqlite::Connection;

use crate::error::Error;
use crate::objects::{clip_item, note, pinboard, timer, todo, usage};
use crate::private_files;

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

/// kv flag: rows deleted before `secure_delete` was on have been wiped (see `Store::wipe_old_rows`).
const WIPED_KEY: &str = "store.wiped";

pub struct Store {
    pub(crate) db: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, Error> {
        if let Some(dir) = path.parent() {
            private_files::create_dir(dir)?;
        }
        // SQLite gives the -wal and -shm files the mode of the main file when it makes them.
        private_files::create(path)?;
        for suffix in ["", "-wal", "-shm"] {
            let mut p = path.as_os_str().to_owned();
            p.push(suffix);
            private_files::tighten(Path::new(&p));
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
        // Deleted rows are overwritten with zeros, not just unlinked: a forgotten secret must be gone.
        db.pragma_update(None, "secure_delete", "ON")?;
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
        let store = Store { db };
        if let Err(e) = store.wipe_old_rows() {
            eprintln!("dockplus: wipe old rows (tried again next start): {e}");
        }
        Ok(store)
    }

    /// Once per database: rebuilds it without what older versions deleted but left readable in the file.
    fn wipe_old_rows(&self) -> Result<(), Error> {
        if clip_item::kv_get(&self.db, WIPED_KEY)?.is_some() {
            return Ok(());
        }
        self.db.execute_batch("VACUUM")?;
        self.checkpoint()?;
        clip_item::kv_set(&self.db, WIPED_KEY, Some("1"))
    }

    /// After deleting something private: the write-ahead log still holds the old pages, so empty it now.
    /// The rows are gone either way; a failure is logged.
    pub(crate) fn scrub(&self) {
        if let Err(e) = self.checkpoint() {
            eprintln!("dockplus: empty the write-ahead log: {e}");
        }
    }

    fn checkpoint(&self) -> Result<(), Error> {
        let busy: bool = self
            .db
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
        if busy {
            return Err(Error::InvalidState("the database is in use".into()));
        }
        Ok(())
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
