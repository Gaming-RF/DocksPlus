//! Live activities for the island: timers, now playing, charging, ordered by the catalog priority; re-sent only on change.

use serde::Serialize;
use serde_json::{json, Value};

use crate::core::{Shared, State};
use crate::objects::timer::{self, Timer, TimerState};

const TABS: &str = include_str!("../../../catalog/island-tabs.toml");

/// Matches `type.Activity` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Activity {
    pub kind: &'static str,
    pub id: String,
    pub title: String,
    pub detail: String,
    pub icon: &'static str,
    pub ends_at_ms: Option<i64>,
    pub percent: Option<f64>,
}

fn priority() -> Vec<String> {
    let root: toml::Value = toml::from_str(TABS).expect("island-tabs.toml");
    root["activity_priority"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Pure: what is live right now, highest priority first (ties: soonest timer first).
pub fn compute(timers: &[Timer], media: Option<&Value>, battery: Option<&Value>) -> Vec<Activity> {
    let mut out: Vec<Activity> = vec![];
    let mut ts: Vec<&Timer> = timers
        .iter()
        .filter(|t| t.state != TimerState::Finished)
        .collect();
    ts.sort_by_key(|t| {
        (
            t.state != TimerState::Running,
            t.ends_at_ms.unwrap_or(i64::MAX),
        )
    });
    for t in ts {
        let paused = t.state == TimerState::Paused;
        out.push(Activity {
            kind: "timer",
            id: t.id.clone(),
            title: if t.label.is_empty() {
                "Timer".into()
            } else {
                t.label.clone()
            },
            detail: if paused {
                "Paused".into()
            } else {
                String::new()
            },
            icon: "timer",
            ends_at_ms: t.ends_at_ms,
            percent: None,
        });
    }
    if let Some(m) = media.filter(|m| m["playing"] == true) {
        let s = |k: &str| m[k].as_str().unwrap_or_default().to_string();
        out.push(Activity {
            kind: "now_playing",
            id: s("player"),
            title: s("title"),
            detail: s("artist"),
            icon: "music",
            ends_at_ms: None,
            percent: None,
        });
    }
    if let Some(b) = battery.filter(|b| b["present"] == true && b["state"] == "charging") {
        out.push(Activity {
            kind: "charging",
            id: "battery".into(),
            title: "Charging".into(),
            detail: String::new(),
            icon: "charging",
            ends_at_ms: None,
            percent: b["percent"].as_f64(),
        });
    }
    let order = priority();
    let rank = |k: &str| order.iter().position(|p| p == k).unwrap_or(usize::MAX);
    out.sort_by_key(|a| rank(a.kind)); // stable: keeps the timer order above
    out
}

pub(crate) fn current(st: &State) -> Vec<Activity> {
    let timers = timer::list(&st.store.db).unwrap_or_default();
    compute(&timers, st.media.as_ref(), st.hub.last("battery"))
}

/// Topics whose events can change the activities.
pub(crate) fn touches(topic: &str) -> bool {
    topic.starts_with("timer.") || topic == "media.changed" || topic == "provider.battery"
}

/// Recompute and emit island.activities if it differs from what was last sent.
pub(crate) fn refresh(shared: &Shared) {
    let changed = {
        let mut st = shared.state.lock().unwrap();
        let now = serde_json::to_value(current(&st)).unwrap_or_default();
        (st.activities != now).then(|| {
            st.activities = now.clone();
            now
        })
    };
    if let Some(list) = changed {
        shared
            .bus
            .emit("island.activities", json!({ "activities": list }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(id: &str, ends: i64, state: TimerState) -> Timer {
        let mut t = Timer::start(id.into(), id.into(), 1000, "test".into(), ends - 1000);
        if state == TimerState::Paused {
            t.pause(ends - 500).unwrap();
        }
        t
    }

    #[test]
    fn priority_order_and_what_counts_as_live() {
        let media = json!({ "player": "p", "title": "Song", "artist": "A", "playing": true });
        let bat = json!({ "present": true, "state": "charging", "percent": 40.0 });
        let ts = [
            timer("late", 9000, TimerState::Running),
            timer("soon", 5000, TimerState::Running),
        ];
        let a = compute(&ts, Some(&media), Some(&bat));
        let kinds: Vec<_> = a.iter().map(|a| (a.kind, a.id.as_str())).collect();
        assert_eq!(
            kinds,
            [
                ("timer", "soon"),
                ("timer", "late"),
                ("now_playing", "p"),
                ("charging", "battery")
            ]
        );
        assert_eq!(a[3].percent, Some(40.0));
    }

    #[test]
    fn paused_music_full_battery_and_finished_timers_are_not_live() {
        let media = json!({ "player": "p", "title": "Song", "playing": false });
        let bat = json!({ "present": true, "state": "full", "percent": 100.0 });
        let mut done = timer("done", 5000, TimerState::Running);
        done.finish("x".into());
        assert!(compute(&[done], Some(&media), Some(&bat)).is_empty());
        let paused = compute(&[timer("p", 5000, TimerState::Paused)], None, None);
        assert_eq!(
            (paused[0].detail.as_str(), paused[0].ends_at_ms),
            ("Paused", None)
        );
    }
}
