//! Task faces: Stopwatch (the shared stopwatch, with laps) and To-do (the shared list); both act on click.

use serde_json::{json, Value};

use crate::{action, rows, Face, Inputs, Options};

/// 83_456 ms -> "1:23.4"; past an hour "1:02:03".
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}.{}", s / 60, s % 60, ms % 1000 / 100)
    }
}

fn stopwatch(size: &str, i: &Inputs) -> Face {
    let s = i
        .stopwatch
        .clone()
        .unwrap_or_else(|| json!({ "state": "reset", "elapsed_ms": 0, "laps": [] }));
    let state = s["state"].as_str().unwrap_or("reset");
    let base = s["elapsed_ms"].as_u64().unwrap_or(0);
    let run = s["started_at_ms"]
        .as_i64()
        .map_or(0, |t| (i.now_ms - t).max(0) as u64);
    let laps: Vec<u64> = s["laps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .collect();
    let mut actions = match state {
        "running" => vec![
            action("Pause", "stopwatch.pause", json!({})),
            action("Lap", "stopwatch.lap", json!({})),
        ],
        _ => vec![action(
            if state == "paused" { "Resume" } else { "Start" },
            "stopwatch.start",
            json!({}),
        )],
    };
    if state != "reset" {
        actions.push(action("Reset", "stopwatch.reset", json!({})));
    }
    let mut prev = 0;
    let splits: Vec<String> = laps
        .iter()
        .enumerate()
        .map(|(n, t)| {
            let line = format!("Lap {}  {}", n + 1, clock(t - prev));
            prev = *t;
            line
        })
        .collect();
    Face {
        kind: "figure".into(),
        // Live faces redraw every 2 s: tenths only when stopped.
        value: if state == "running" {
            clock(base + run)
                .split('.')
                .next()
                .unwrap_or_default()
                .to_string()
        } else {
            clock(base + run)
        },
        detail: match state {
            "running" => "Click to pause".into(),
            "paused" => "Paused".into(),
            _ => "Click to start".into(),
        },
        lines: splits.into_iter().rev().take(rows(size)).collect(),
        live: state == "running",
        actions,
        ..Face::default()
    }
}

fn todo(size: &str, i: &Inputs) -> Face {
    let open: Vec<&Value> = i.todos.iter().filter(|t| t["done"] != true).collect();
    let done = i.todos.len() - open.len();
    let mut actions = vec![action(
        "Add to-do…",
        "todo.add",
        json!({ "text": "{text}" }),
    )];
    for t in open.iter().take(rows(size) + 1) {
        let text = t["text"].as_str().unwrap_or_default();
        actions.push(action(
            &format!("Done: {text}"),
            "todo.set_done",
            json!({ "id": t["id"], "done": true }),
        ));
    }
    if done > 0 {
        actions.push(action("Clear done", "todo.clear_done", json!({})));
    }
    Face {
        kind: "list".into(),
        value: match open.len() {
            0 => "All done".into(),
            1 => "1 to do".into(),
            n => format!("{n} to do"),
        },
        detail: if done > 0 {
            format!("{done} done")
        } else {
            String::new()
        },
        lines: open
            .iter()
            .take(rows(size))
            .map(|t| format!("○ {}", t["text"].as_str().unwrap_or_default()))
            .collect(),
        actions,
        ..Face::default()
    }
}

pub(crate) fn face(widget: &str, size: &str, _o: &Options, i: &Inputs) -> Option<Face> {
    Some(match widget {
        "stopwatch" => stopwatch(size, i),
        "todo" => todo(size, i),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn clocks() {
        assert_eq!(super::clock(83_456), "1:23.4");
        assert_eq!(super::clock(3_723_000), "1:02:03");
    }
}
