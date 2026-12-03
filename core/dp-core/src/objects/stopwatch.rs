//! Stopwatch object: one shared stopwatch (Dock, Widgets, CLI) with laps; pure transitions, saved as JSON in the kv table.

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// Matches `type.Stopwatch` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Stopwatch {
    /// running | paused | reset
    pub state: String,
    /// While running: when the current run started (elapsed_ms counts the runs before it).
    pub started_at_ms: Option<i64>,
    pub elapsed_ms: u64,
    /// Lap times (total elapsed at each lap), oldest first.
    pub laps: Vec<u64>,
}

pub const MAX_LAPS: usize = 99;

impl Stopwatch {
    pub fn new() -> Self {
        Stopwatch {
            state: "reset".into(),
            ..Stopwatch::default()
        }
    }

    pub fn running(&self) -> bool {
        self.state == "running"
    }

    /// Elapsed at `now`, including the current run.
    pub fn at(&self, now: i64) -> u64 {
        self.elapsed_ms + self.started_at_ms.map_or(0, |s| (now - s).max(0) as u64)
    }

    pub fn start(&mut self, now: i64) {
        if !self.running() {
            self.state = "running".into();
            self.started_at_ms = Some(now);
        }
    }

    pub fn pause(&mut self, now: i64) {
        if self.running() {
            self.elapsed_ms = self.at(now);
            self.started_at_ms = None;
            self.state = "paused".into();
        }
    }

    pub fn lap(&mut self, now: i64) -> Result<(), Error> {
        if !self.running() {
            return Err(Error::BadArgs("the stopwatch is not running".into()));
        }
        if self.laps.len() < MAX_LAPS {
            self.laps.push(self.at(now));
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        *self = Stopwatch::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_pauses_laps_resets() {
        let mut s = Stopwatch::new();
        assert!(s.lap(0).is_err());
        s.start(1_000);
        s.lap(3_000).unwrap();
        s.pause(4_000);
        assert_eq!((s.at(99_000), s.laps.clone()), (3_000, vec![2_000]));
        s.start(10_000);
        s.start(11_000); // already running: no restart
        assert_eq!(s.at(12_000), 5_000);
        s.reset();
        assert_eq!(s, Stopwatch::new());
    }
}
