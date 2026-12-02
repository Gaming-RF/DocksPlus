//! Timer display helpers for Rust shells (same rules as gnome/extension/src/timer-format.ts).

use crate::Timer;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn remaining_ms(t: &Timer, now: i64) -> u64 {
    match (t.state.as_str(), t.ends_at_ms) {
        ("running", Some(end)) => (end - now).max(0) as u64,
        ("finished", _) => 0,
        _ => t.remaining_ms,
    }
}

/// "4:05", "1:02:03"; seconds round up so a fresh 5 min timer shows 5:00.
pub fn format(t: &Timer, now: i64) -> String {
    let s = remaining_ms(t, now).div_ceil(1000);
    let (h, m, ss) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{ss:02}")
    } else {
        format!("{m}:{ss:02}")
    }
}

/// Shown in a bar: soonest running, else newest finished, else first paused.
pub fn soonest(list: &[Timer]) -> Option<&Timer> {
    let running = list
        .iter()
        .filter(|t| t.state == "running")
        .min_by_key(|t| t.ends_at_ms.unwrap_or(i64::MAX));
    running
        .or_else(|| {
            list.iter()
                .filter(|t| t.state == "finished")
                .max_by_key(|t| t.created_at_ms)
        })
        .or_else(|| list.iter().find(|t| t.state == "paused"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str, state: &str, ends: Option<i64>, rem: u64, created: i64) -> Timer {
        Timer {
            id: id.into(),
            label: id.into(),
            duration_ms: 300_000,
            state: state.into(),
            ends_at_ms: ends,
            remaining_ms: rem,
            started_by: "cli".into(),
            ring_owner: None,
            created_at_ms: created,
        }
    }

    #[test]
    fn formats_and_rounds_up() {
        let x = t("a", "running", Some(300_000), 300_000, 0);
        assert_eq!(format(&x, 0), "5:00");
        assert_eq!(format(&x, 1), "5:00");
        assert_eq!(format(&x, 1000), "4:59");
        assert_eq!(format(&t("b", "paused", None, 3_723_000, 0), 0), "1:02:03");
        assert_eq!(format(&t("c", "finished", None, 9, 0), 0), "0:00");
    }

    #[test]
    fn picks_soonest_running_then_finished_then_paused() {
        let list = vec![
            t("p", "paused", None, 1, 0),
            t("f", "finished", None, 0, 5),
            t("r2", "running", Some(900), 0, 0),
            t("r1", "running", Some(500), 0, 0),
        ];
        assert_eq!(soonest(&list).unwrap().id, "r1");
        assert_eq!(soonest(&list[..2]).unwrap().id, "f");
        assert_eq!(soonest(&list[..1]).unwrap().id, "p");
        assert!(soonest(&[]).is_none());
    }
}
