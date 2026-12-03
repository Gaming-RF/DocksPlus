//! Focus and media faces: timer, pomodoro, now playing, photo frame, note.

use serde_json::json;

use crate::faces_system::f;
use crate::{action, opt, rows, Face, Inputs, Options};

fn timer(i: &Inputs, pomodoro: bool) -> Face {
    let pick = i
        .timers
        .iter()
        .filter(|t| t["state"] == "running" || t["state"] == "paused")
        .min_by_key(|t| t["ends_at_ms"].as_i64().unwrap_or(i64::MAX));
    let Some(t) = pick else {
        let idle = if pomodoro { "25:00" } else { "No timer" };
        return Face {
            kind: "ring".into(),
            value: idle.into(),
            detail: "Click to start".into(),
            progress: Some(0.0),
            actions: vec![action(
                if pomodoro {
                    "Start focus"
                } else {
                    "Start 5 min"
                },
                "timer.start",
                json!({ "label": if pomodoro { "Focus" } else { "Timer" }, "duration_ms": if pomodoro { 1_500_000 } else { 300_000 }, "surface": "widgets" }),
            )],
            ..Face::default()
        };
    };
    let left = match t["state"].as_str() {
        Some("running") => (t["ends_at_ms"].as_i64().unwrap_or(i.now_ms) - i.now_ms).max(0) as f64,
        _ => f(t, "remaining_ms"),
    };
    let total = f(t, "duration_ms").max(1.0);
    let s = (left / 1000.0).ceil() as u64;
    Face {
        kind: "ring".into(),
        value: format!("{}:{:02}", s / 60, s % 60),
        detail: t["label"].as_str().unwrap_or("").into(),
        progress: Some(1.0 - left / total),
        live: true,
        actions: if t["state"] == "running" {
            vec![
                action("Pause", "timer.pause", json!({ "id": t["id"] })),
                action("Cancel", "timer.cancel", json!({ "id": t["id"] })),
            ]
        } else {
            vec![
                action("Resume", "timer.resume", json!({ "id": t["id"] })),
                action("Cancel", "timer.cancel", json!({ "id": t["id"] })),
            ]
        },
        ..Face::default()
    }
}

fn now_playing(size: &str, i: &Inputs) -> Face {
    let Some(m) = &i.media else {
        return Face {
            kind: "figure".into(),
            value: "Nothing playing".into(),
            ..Face::default()
        };
    };
    let len = f(m, "length_ms");
    let ran = if m["playing"] == true {
        (i.now_ms - m["position_at_ms"].as_i64().unwrap_or(i.now_ms)).max(0) as f64
    } else {
        0.0
    };
    Face {
        kind: "figure".into(),
        value: m["title"].as_str().unwrap_or("").into(),
        detail: m["artist"].as_str().unwrap_or("").into(),
        progress: (len > 0.0).then(|| ((f(m, "position_ms") + ran) / len).clamp(0.0, 1.0)),
        image: if size == "S" {
            None
        } else {
            m["art_path"].as_str().map(str::to_string)
        },
        live: true,
        actions: vec![
            action(
                if m["playing"] == true {
                    "Pause"
                } else {
                    "Play"
                },
                "media.control",
                json!({ "action": "toggle" }),
            ),
            action("Next", "media.control", json!({ "action": "next" })),
            action("Previous", "media.control", json!({ "action": "prev" })),
        ],
        ..Face::default()
    }
}

/// Option "folder"; the picture changes every hour.
fn photo_frame(o: &Options, i: &Inputs) -> Face {
    if opt(o, "folder").is_none() {
        return Face {
            kind: "text".into(),
            value: "Pick a folder".into(),
            detail: "Option folder = a path".into(),
            ..Face::default()
        };
    }
    if i.photos.is_empty() {
        return Face {
            kind: "text".into(),
            value: "No pictures".into(),
            ..Face::default()
        };
    }
    let hour = (i.now_ms / 3_600_000) as usize;
    Face {
        kind: "image".into(),
        image: Some(i.photos[hour % i.photos.len()].clone()),
        ..Face::default()
    }
}

fn note(size: &str, o: &Options, i: &Inputs) -> Face {
    let pick = match opt(o, "note") {
        Some(id) => i.notes.iter().find(|n| n["id"] == id),
        None => i.notes.first(),
    };
    let body = pick.and_then(|n| n["body"].as_str()).unwrap_or("");
    if body.trim().is_empty() {
        return Face {
            kind: "text".into(),
            value: "Empty note".into(),
            ..Face::default()
        };
    }
    let mut lines = body.lines().filter(|l| !l.trim().is_empty());
    let first = lines.next().unwrap_or("").to_string();
    Face {
        kind: "text".into(),
        value: first,
        lines: lines.take(rows(size)).map(str::to_string).collect(),
        ..Face::default()
    }
}

pub(crate) fn face(widget: &str, size: &str, o: &Options, i: &Inputs) -> Option<Face> {
    Some(match widget {
        "timer" => timer(i, false),
        "pomodoro" => timer(i, true),
        "now_playing" => now_playing(size, i),
        "photo_frame" => photo_frame(o, i),
        "note" => note(size, o, i),
        _ => return None,
    })
}
