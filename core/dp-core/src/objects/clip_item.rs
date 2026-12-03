//! Clipboard item object: one stored copy (text, link, image, files…) and its SQLite table.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::Error;

/// Matches `type.ClipItem` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub text: String,
    pub files: Vec<String>,
    pub blob: Option<String>,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub source_app: String,
    pub copied_at_ms: i64,
    pub pinboard: Option<String>,
    pub secret: Option<String>,
    pub expires_at_ms: Option<i64>,
    /// The copy's rich text (text/html), offered again next to the plain text.
    #[serde(default)]
    pub html: Option<String>,
}

pub(crate) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS clip_item (
    id TEXT PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL, text TEXT NOT NULL,
    files TEXT NOT NULL, blob TEXT, width INTEGER NOT NULL, height INTEGER NOT NULL,
    bytes INTEGER NOT NULL, source_app TEXT NOT NULL, copied_at_ms INTEGER NOT NULL,
    pinboard TEXT, secret TEXT, expires_at_ms INTEGER, hash TEXT NOT NULL UNIQUE);
CREATE INDEX IF NOT EXISTS clip_item_copied ON clip_item (copied_at_ms);
CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL)";

/// Migration: rich text kept next to the plain text.
pub(crate) const HTML_COLUMN: &str = "ALTER TABLE clip_item ADD COLUMN html TEXT";

const COLS: &str = "id, kind, title, text, files, blob, width, height, bytes, source_app, \
                    copied_at_ms, pinboard, secret, expires_at_ms, html";

fn from_row(r: &Row) -> rusqlite::Result<ClipItem> {
    Ok(ClipItem {
        id: r.get(0)?,
        kind: r.get(1)?,
        title: r.get(2)?,
        text: r.get(3)?,
        files: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
        blob: r.get(5)?,
        width: r.get(6)?,
        height: r.get(7)?,
        bytes: r.get::<_, i64>(8)? as u64,
        source_app: r.get(9)?,
        copied_at_ms: r.get(10)?,
        pinboard: r.get(11)?,
        secret: r.get(12)?,
        expires_at_ms: r.get(13)?,
        html: r.get(14)?,
    })
}

pub(crate) fn insert(db: &Connection, c: &ClipItem, hash: &str) -> Result<(), Error> {
    db.execute(
        &format!("INSERT INTO clip_item ({COLS}, hash) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)"),
        params![
            c.id,
            c.kind,
            c.title,
            c.text,
            serde_json::to_string(&c.files)?,
            c.blob,
            c.width,
            c.height,
            c.bytes as i64,
            c.source_app,
            c.copied_at_ms,
            c.pinboard,
            c.secret,
            c.expires_at_ms,
            c.html,
            hash
        ],
    )?;
    Ok(())
}

/// Copied again: move to the top (and refresh the source app and secret expiry).
pub(crate) fn touch(
    db: &Connection,
    id: &str,
    now: i64,
    source_app: Option<&str>,
    expires_at_ms: Option<i64>,
) -> Result<ClipItem, Error> {
    db.execute(
        "UPDATE clip_item SET copied_at_ms = ?2, source_app = COALESCE(?3, source_app),
         expires_at_ms = CASE WHEN expires_at_ms IS NULL THEN NULL ELSE COALESCE(?4, expires_at_ms) END
         WHERE id = ?1",
        params![id, now, source_app, expires_at_ms],
    )?;
    get(db, id)
}

pub(crate) fn by_hash(db: &Connection, hash: &str) -> Result<Option<String>, Error> {
    Ok(db
        .query_row("SELECT id FROM clip_item WHERE hash = ?1", [hash], |r| {
            r.get(0)
        })
        .optional()?)
}

pub(crate) fn get(db: &Connection, id: &str) -> Result<ClipItem, Error> {
    db.query_row(
        &format!("SELECT {COLS} FROM clip_item WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| Error::NotFound(format!("clipboard item {id}")))
}

/// Newest first; `kind` / `pinned` narrow it.
pub(crate) fn list(
    db: &Connection,
    kind: Option<&str>,
    pinned: bool,
    limit: usize,
) -> Result<Vec<ClipItem>, Error> {
    let mut st = db.prepare_cached(&format!(
        "SELECT {COLS} FROM clip_item
         WHERE (?1 IS NULL OR kind = ?1) AND (?2 = 0 OR pinboard IS NOT NULL)
         ORDER BY copied_at_ms DESC, id DESC LIMIT ?3"
    ))?;
    let rows = st.query_map(params![kind, pinned as i32, limit as i64], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What search looks at: no blobs, no html, and only the head of long text (search reads 4 KiB at most).
pub(crate) struct SearchRow {
    pub id: String,
    pub title: String,
    pub text: String,
    pub source_app: String,
    pub files: Vec<String>,
    pub copied_at_ms: i64,
}

pub(crate) fn search_rows(
    db: &Connection,
    kind: Option<&str>,
    pinned: bool,
) -> Result<Vec<SearchRow>, Error> {
    let mut st = db.prepare_cached(
        "SELECT id, title, substr(text, 1, 4096), source_app, files, copied_at_ms FROM clip_item
         WHERE (?1 IS NULL OR kind = ?1) AND (?2 = 0 OR pinboard IS NOT NULL)
         ORDER BY copied_at_ms DESC, id DESC",
    )?;
    let rows = st.query_map(params![kind, pinned as i32], |r| {
        Ok(SearchRow {
            id: r.get(0)?,
            title: r.get(1)?,
            text: r.get(2)?,
            source_app: r.get(3)?,
            files: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
            copied_at_ms: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn set_pinboard(
    db: &Connection,
    id: &str,
    board: Option<&str>,
) -> Result<ClipItem, Error> {
    if db.execute(
        "UPDATE clip_item SET pinboard = ?2 WHERE id = ?1",
        params![id, board],
    )? == 0
    {
        return Err(Error::NotFound(format!("clipboard item {id}")));
    }
    get(db, id)
}

/// Unpins every item on a deleted board.
pub(crate) fn unpin_board(db: &Connection, board: &str) -> Result<Vec<String>, Error> {
    let ids = ids_where(db, "pinboard = ?1", params![board])?;
    db.execute(
        "UPDATE clip_item SET pinboard = NULL WHERE pinboard = ?1",
        [board],
    )?;
    Ok(ids.into_iter().map(|(id, _)| id).collect())
}

fn ids_where(
    db: &Connection,
    cond: &str,
    p: impl rusqlite::Params,
) -> Result<Vec<(String, Option<String>)>, Error> {
    let mut st = db.prepare(&format!("SELECT id, blob FROM clip_item WHERE {cond}"))?;
    let rows = st.query_map(p, |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Deletes rows matching `cond`; returns (id, blob path) of each so callers emit events and drop blobs.
pub(crate) fn delete_where(
    db: &Connection,
    cond: &str,
    p: impl rusqlite::Params + Clone,
) -> Result<Vec<(String, Option<String>)>, Error> {
    let gone = ids_where(db, cond, p.clone())?;
    db.execute(&format!("DELETE FROM clip_item WHERE {cond}"), p)?;
    Ok(gone)
}

/// Retention: secrets past expiry, unpinned items older than `min_copied_at`, and unpinned beyond `max_items`.
pub(crate) fn prune(
    db: &Connection,
    now: i64,
    min_copied_at: Option<i64>,
    max_items: Option<u32>,
) -> Result<Vec<(String, Option<String>)>, Error> {
    let mut gone = delete_where(
        db,
        "expires_at_ms IS NOT NULL AND expires_at_ms <= ?1",
        params![now],
    )?;
    if let Some(min) = min_copied_at {
        gone.extend(delete_where(
            db,
            "pinboard IS NULL AND copied_at_ms < ?1",
            params![min],
        )?);
    }
    if let Some(max) = max_items {
        gone.extend(delete_where(
            db,
            "pinboard IS NULL AND id NOT IN (SELECT id FROM clip_item WHERE pinboard IS NULL
             ORDER BY copied_at_ms DESC, id DESC LIMIT ?1)",
            params![max],
        )?);
    }
    Ok(gone)
}

/// Earliest secret expiry, for the scheduler.
pub(crate) fn next_expiry(db: &Connection) -> Result<Option<i64>, Error> {
    Ok(db.query_row("SELECT MIN(expires_at_ms) FROM clip_item", [], |r| r.get(0))?)
}

pub(crate) fn count(db: &Connection) -> Result<u32, Error> {
    Ok(db.query_row("SELECT COUNT(*) FROM clip_item", [], |r| r.get(0))?)
}

pub(crate) fn kv_get(db: &Connection, key: &str) -> Result<Option<String>, Error> {
    Ok(db
        .query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0))
        .optional()?)
}

pub(crate) fn kv_set(db: &Connection, key: &str, value: Option<&str>) -> Result<(), Error> {
    match value {
        Some(v) => db.execute(
            "INSERT OR REPLACE INTO kv (key, value) VALUES (?1, ?2)",
            [key, v],
        )?,
        None => db.execute("DELETE FROM kv WHERE key = ?1", [key])?,
    };
    Ok(())
}
