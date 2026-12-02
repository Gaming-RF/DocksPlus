//! Timer object: pure state transitions (start/pause/resume/finish) and its SQLite table.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerState {
    Running,
    Paused,
    Finished,
}

impl TimerState {
    fn as_str(&self) -> &'static str {
        match self {
            TimerState::Running => "running",
            TimerState::Paused => "paused",
            TimerState::Finished => "finished",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "running" => TimerState::Running,
            "paused" => TimerState::Paused,
            _ => TimerState::Finished,
        }
    }
}

/// Matches `type.Timer` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timer {
    pub id: String,
    pub label: String,
    pub duration_ms: u64,
    pub state: TimerState,
    pub ends_at_ms: Option<i64>,
    pub remaining_ms: u64,
    pub started_by: String,
    pub ring_owner: Option<String>,
    pub created_at_ms: i64,
}

impl Timer {
    pub fn start(id: String, label: String, duration_ms: u64, surface: String, now: i64) -> Self {
        Timer {
            id,
            label,
            duration_ms,
            state: TimerState::Running,
            ends_at_ms: Some(now + duration_ms as i64),
            remaining_ms: duration_ms,
            started_by: surface,
            ring_owner: None,
            created_at_ms: now,
        }
    }

    pub fn pause(&mut self, now: i64) -> Result<(), Error> {
        match (self.state.clone(), self.ends_at_ms) {
            (TimerState::Running, Some(end)) => {
                self.remaining_ms = (end - now).max(0) as u64;
                self.ends_at_ms = None;
                self.state = TimerState::Paused;
                Ok(())
            }
            _ => Err(Error::InvalidState(format!(
                "timer {} is not running",
                self.id
            ))),
        }
    }

    pub fn resume(&mut self, now: i64) -> Result<(), Error> {
        if self.state != TimerState::Paused {
            return Err(Error::InvalidState(format!(
                "timer {} is not paused",
                self.id
            )));
        }
        self.ends_at_ms = Some(now + self.remaining_ms as i64);
        self.state = TimerState::Running;
        Ok(())
    }

    pub fn is_due(&self, now: i64) -> bool {
        self.state == TimerState::Running && self.ends_at_ms.is_some_and(|e| e <= now)
    }

    pub fn finish(&mut self, ring_owner: String) {
        self.state = TimerState::Finished;
        self.remaining_ms = 0;
        self.ring_owner = Some(ring_owner);
    }
}

pub(crate) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS timer (
    id TEXT PRIMARY KEY, label TEXT NOT NULL, duration_ms INTEGER NOT NULL,
    state TEXT NOT NULL, ends_at_ms INTEGER, remaining_ms INTEGER NOT NULL,
    started_by TEXT NOT NULL, ring_owner TEXT, created_at_ms INTEGER NOT NULL)";

const COLS: &str =
    "id, label, duration_ms, state, ends_at_ms, remaining_ms, started_by, ring_owner, created_at_ms";

fn from_row(r: &Row) -> rusqlite::Result<Timer> {
    Ok(Timer {
        id: r.get(0)?,
        label: r.get(1)?,
        duration_ms: r.get::<_, i64>(2)? as u64,
        state: TimerState::parse(&r.get::<_, String>(3)?),
        ends_at_ms: r.get(4)?,
        remaining_ms: r.get::<_, i64>(5)? as u64,
        started_by: r.get(6)?,
        ring_owner: r.get(7)?,
        created_at_ms: r.get(8)?,
    })
}

pub(crate) fn save(db: &Connection, t: &Timer) -> Result<(), Error> {
    db.execute(
        &format!("INSERT OR REPLACE INTO timer ({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)"),
        params![
            t.id,
            t.label,
            t.duration_ms as i64,
            t.state.as_str(),
            t.ends_at_ms,
            t.remaining_ms as i64,
            t.started_by,
            t.ring_owner,
            t.created_at_ms
        ],
    )?;
    Ok(())
}

pub(crate) fn get(db: &Connection, id: &str) -> Result<Timer, Error> {
    db.query_row(
        &format!("SELECT {COLS} FROM timer WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| Error::NotFound(format!("timer {id}")))
}

pub(crate) fn list(db: &Connection) -> Result<Vec<Timer>, Error> {
    let mut st = db.prepare(&format!(
        "SELECT {COLS} FROM timer ORDER BY created_at_ms, id"
    ))?;
    let rows = st.query_map([], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn delete(db: &Connection, id: &str) -> Result<(), Error> {
    if db.execute("DELETE FROM timer WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound(format!("timer {id}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Timer {
        Timer::start("a".into(), "Tea".into(), 60_000, "cli".into(), 1_000)
    }

    #[test]
    fn pause_keeps_remaining_and_resume_moves_end() {
        let mut x = t();
        x.pause(21_000).unwrap();
        assert_eq!(x.remaining_ms, 40_000);
        assert_eq!(x.ends_at_ms, None);
        x.resume(100_000).unwrap();
        assert_eq!(x.ends_at_ms, Some(140_000));
        assert!(!x.is_due(139_999));
        assert!(x.is_due(140_000));
    }

    #[test]
    fn pause_after_end_clamps_to_zero_and_double_pause_fails() {
        let mut x = t();
        x.pause(999_999).unwrap();
        assert_eq!(x.remaining_ms, 0);
        assert!(x.pause(1).is_err());
    }

    #[test]
    fn resume_requires_paused() {
        assert!(t().resume(5).is_err());
    }
}
