//! Live activities for the island (timers, now playing, meeting, download, headphones, charging) in catalog priority; re-sent only on change.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::PoisonError;

use serde::Serialize;
use serde_json::{json, Value};

use crate::api_calendar::{self, CalEvent};
use crate::clock::now_ms;
use crate::core::{Shared, State};
use crate::objects::timer::{self, Timer, TimerState};

/// A headset shows as an activity this long after it connects.
pub const HEADPHONES_MS: i64 = 20_000;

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

/// Everything activities are made from.
#[derive(Default)]
pub struct Inputs<'a> {
    pub timers: &'a [Timer],
    pub media: Option<&'a Value>,
    pub battery: Option<&'a Value>,
    pub calendar: &'a [CalEvent],
    pub downloads: Option<&'a Value>,
    pub devices: Option<&'a Value>,
    /// Device name -> first seen connected.
    pub device_seen: Option<&'a BTreeMap<String, i64>>,
    pub now: i64,
}

fn is_headset(d: &Value) -> bool {
    matches!(d["kind"].as_str(), Some("headset" | "headphones"))
}

/// Pure: what is live right now, highest priority first (ties: soonest timer first).
pub fn compute(i: &Inputs) -> Vec<Activity> {
    let (timers, media, battery) = (i.timers, i.media, i.battery);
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
    if let Some(e) = api_calendar::meeting(i.calendar, i.now) {
        let started = e.start_ms <= i.now;
        out.push(Activity {
            kind: "up_next",
            id: e.id.clone(),
            title: e.title.clone(),
            detail: if started { "Now".into() } else { String::new() },
            icon: "up_next",
            ends_at_ms: (!started).then_some(e.start_ms),
            percent: None,
        });
    }
    let active = i
        .downloads
        .and_then(|d| d["active"].as_array())
        .filter(|a| !a.is_empty());
    if let Some(list) = active {
        let first = &list[0];
        out.push(Activity {
            kind: "download",
            id: first["path"].as_str().unwrap_or_default().into(),
            title: if list.len() == 1 {
                first["name"].as_str().unwrap_or_default().into()
            } else {
                format!("{} downloads", list.len())
            },
            detail: String::new(),
            icon: "download",
            ends_at_ms: None,
            percent: None,
        });
    }
    let devices = i.devices.and_then(|d| d["devices"].as_array());
    for d in devices.into_iter().flatten().filter(|d| is_headset(d)) {
        let name = d["name"].as_str().unwrap_or_default();
        let seen = i
            .device_seen
            .and_then(|m| m.get(name))
            .copied()
            .unwrap_or(i.now);
        if i.now - seen < HEADPHONES_MS {
            out.push(Activity {
                kind: "headphones",
                id: name.into(),
                title: name.into(),
                detail: "Connected".into(),
                icon: "headphones",
                ends_at_ms: None,
                percent: d["percent"].as_f64(),
            });
        }
    }
    let order = priority();
    let rank = |k: &str| order.iter().position(|p| p == k).unwrap_or(usize::MAX);
    out.sort_by_key(|a| rank(a.kind)); // stable: keeps the timer order above
    out
}

pub(crate) fn current(st: &State) -> Vec<Activity> {
    let timers = timer::list(&st.store.db).unwrap_or_default();
    compute(&Inputs {
        timers: &timers,
        media: st.media.as_ref(),
        battery: st.hub.last("battery"),
        calendar: &st.calendar,
        downloads: st.hub.last("downloads"),
        devices: st.hub.last("devices"),
        device_seen: Some(&st.device_seen),
        now: now_ms(),
    })
}

/// Remember when each headset first showed up; forget the ones that left.
fn note_devices(st: &mut State, now: i64) {
    let names: Vec<String> = st
        .hub
        .last("devices")
        .and_then(|d| d["devices"].as_array())
        .into_iter()
        .flatten()
        .filter(|d| is_headset(d))
        .filter_map(|d| d["name"].as_str().map(str::to_string))
        .collect();
    st.device_seen.retain(|n, _| names.contains(n));
    for n in names {
        st.device_seen.entry(n).or_insert(now);
    }
}

/// Next time the activities change without an event (meeting soon / started / over, headset shown long enough).
pub(crate) fn next_change(st: &State, now: i64) -> Option<i64> {
    let cal = api_calendar::next_change(&st.calendar, now);
    let heads = st
        .device_seen
        .values()
        .map(|t| t + HEADPHONES_MS)
        .filter(|t| *t > now)
        .min();
    [cal, heads].into_iter().flatten().min()
}

/// Topics whose events can change the activities.
pub(crate) fn touches(topic: &str) -> bool {
    topic.starts_with("timer.")
        || matches!(
            topic,
            "media.changed"
                | "provider.battery"
                | "provider.devices"
                | "provider.downloads"
                | "calendar.changed"
        )
}

thread_local! {
    /// This thread is sending island.activities: a listener that calls back into the core must not wait for itself.
    static SENDING: Cell<bool> = const { Cell::new(false) };
}

/// Recompute and emit island.activities if it differs from what was last sent. One thread at a time, sending included:
/// otherwise a newer list could go out before an older one, or a call return before its event is out.
pub(crate) fn refresh(shared: &Shared) {
    if SENDING.get() {
        return send(shared);
    }
    // Listeners run inside the turn; one that panics must not stop the island for good.
    let turn = shared.activities_turn.lock();
    let _turn = turn.unwrap_or_else(PoisonError::into_inner);
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            SENDING.set(false);
        }
    }
    let _done = Done;
    SENDING.set(true);
    send(shared);
}

fn send(shared: &Shared) {
    let changed = {
        let mut st = shared.state.lock().unwrap();
        note_devices(&mut st, now_ms());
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
        let a = compute(&Inputs {
            timers: &ts,
            media: Some(&media),
            battery: Some(&bat),
            ..Inputs::default()
        });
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
        let done = [done];
        let i = Inputs {
            timers: &done,
            media: Some(&media),
            battery: Some(&bat),
            ..Inputs::default()
        };
        assert!(compute(&i).is_empty());
        let p = [timer("p", 5000, TimerState::Paused)];
        let paused = compute(&Inputs {
            timers: &p,
            ..Inputs::default()
        });
        assert_eq!(
            (paused[0].detail.as_str(), paused[0].ends_at_ms),
            ("Paused", None)
        );
    }

    #[test]
    fn meeting_download_and_headphones() {
        let cal = [CalEvent {
            id: "e".into(),
            title: "Standup".into(),
            start_ms: 600_000,
            end_ms: 900_000,
            all_day: false,
            url: None,
        }];
        let dl = json!({ "active": [{ "name": "a.iso", "path": "/d/a.iso", "bytes": 5 }] });
        let dev = json!({ "devices": [
            { "name": "Buds", "kind": "headset", "percent": 80.0, "charging": false },
            { "name": "Mouse", "kind": "mouse", "percent": 50.0, "charging": false }
        ] });
        let seen = BTreeMap::from([("Buds".to_string(), 100_000)]);
        let i = Inputs {
            calendar: &cal,
            downloads: Some(&dl),
            devices: Some(&dev),
            device_seen: Some(&seen),
            now: 110_000,
            ..Inputs::default()
        };
        let kinds: Vec<_> = compute(&i).iter().map(|a| a.kind).collect();
        assert_eq!(kinds, ["up_next", "download", "headphones"]);
        assert_eq!(compute(&i)[0].ends_at_ms, Some(600_000));
        let later = Inputs {
            now: 100_000 + HEADPHONES_MS,
            ..i
        };
        let kinds: Vec<_> = compute(&later).iter().map(|a| a.kind).collect();
        assert_eq!(kinds, ["up_next", "download"], "headset only shows briefly");
    }
}
