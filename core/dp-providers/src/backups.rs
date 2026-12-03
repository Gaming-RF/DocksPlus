//! Backups provider: when Deja Dup last backed up (its GSettings, read with `gsettings get`) or the newest Timeshift snapshot.

use std::process::Command;

use crate::ai_usage::iso_ms;
use crate::Provider;

/// Deja Dup stores e.g. '2026-12-01T10:00:00.123456Z' (empty = never).
pub fn parse_gsettings(out: &str) -> Option<i64> {
    let v = out.trim().trim_matches('\'');
    (!v.is_empty()).then(|| iso_ms(v)).flatten()
}

/// Timeshift snapshot folders are named "2026-12-01_10-00-01".
pub fn parse_snapshot(name: &str) -> Option<i64> {
    let iso = format!(
        "{}T{}Z",
        name.get(..10)?,
        name.get(11..19)?.replace('-', ":")
    );
    iso_ms(&iso)
}

fn deja_dup() -> Option<i64> {
    let out = Command::new("gsettings")
        .args(["get", "org.gnome.DejaDup", "last-backup"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| parse_gsettings(&String::from_utf8_lossy(&out.stdout)))
        .flatten()
}

fn timeshift() -> Option<i64> {
    std::fs::read_dir("/timeshift/snapshots")
        .ok()?
        .flatten()
        .filter_map(|e| parse_snapshot(&e.file_name().to_string_lossy()))
        .max()
}

pub struct Backups;

impl Provider for Backups {
    fn id(&self) -> &'static str {
        "backups"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let (tool, last) = match (deja_dup(), timeshift()) {
            (Some(d), Some(t)) if t > d => ("timeshift", Some(t)),
            (Some(d), _) => ("deja_dup", Some(d)),
            (None, Some(t)) => ("timeshift", Some(t)),
            (None, None) => ("", None),
        };
        Some(serde_json::json!({ "tool": tool, "last_ms": last }))
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates() {
        assert_eq!(super::parse_gsettings("''\n"), None);
        assert_eq!(
            super::parse_gsettings("'1970-01-01T00:00:01.5Z'"),
            Some(1500)
        );
        assert_eq!(super::parse_snapshot("1970-01-01_00-01-00"), Some(60_000));
    }
}
