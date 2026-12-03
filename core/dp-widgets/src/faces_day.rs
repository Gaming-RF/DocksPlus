//! Day faces: moon, daylight (sunrise / sunset), word of the day, today at a glance.

use serde::Deserialize;

use crate::time::{self, Local, MONTHS, WEEKDAYS};
use crate::{opt, rows, Face, Inputs, Options};

fn moon(i: &Inputs) -> Face {
    let p = time::moon_phase(i.now_ms);
    let lit = time::moon_lit(p);
    Face {
        kind: "ring".into(),
        style: "moon".into(),
        value: time::moon_name(p).into(),
        detail: format!("{:.0}% lit", lit * 100.0),
        progress: Some(p),
        ..Face::default()
    }
}

/// Option "place" = "lat,lon".
fn daylight(l: &Local, o: &Options, i: &Inputs) -> Face {
    let place = opt(o, "place").and_then(|p| {
        let (a, b) = p.split_once(',')?;
        Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?))
    });
    let Some((lat, lon)) = place else {
        return Face {
            kind: "text".into(),
            value: "Set a place".into(),
            detail: "Option place = lat,lon".into(),
            ..Face::default()
        };
    };
    match time::sun_times(l.days, lat, lon, i.offset_min) {
        Some((rise, set)) => {
            let now = l.secs as f64 / 60.0;
            Face {
                kind: "ring".into(),
                value: if now < set {
                    time::hm(set)
                } else {
                    time::hm(rise)
                },
                detail: if now < set {
                    "sunset".into()
                } else {
                    "sunrise".into()
                },
                lines: vec![
                    format!("Up {}", time::hm(rise)),
                    format!("Down {}", time::hm(set)),
                ],
                progress: Some(((now - rise) / (set - rise)).clamp(0.0, 1.0)),
                ..Face::default()
            }
        }
        None => Face {
            kind: "text".into(),
            value: "No sunrise today".into(),
            ..Face::default()
        },
    }
}

#[derive(Deserialize)]
struct Word {
    word: String,
    kind: String,
    meaning: String,
}
#[derive(Deserialize)]
struct Words {
    word: Vec<Word>,
}

fn word_of_day(l: &Local, size: &str) -> Face {
    let w: Words = toml::from_str(include_str!("../../../catalog/words.toml")).expect("words.toml");
    let doy = (l.days - time::days_from(l.year, 1, 1)) as usize;
    let today = &w.word[doy % w.word.len()];
    Face {
        kind: "text".into(),
        value: today.word.clone(),
        detail: today.kind.clone(),
        lines: if size == "S" {
            vec![]
        } else {
            vec![today.meaning.clone()]
        },
        ..Face::default()
    }
}

fn today(l: &Local, size: &str, i: &Inputs) -> Face {
    let mut lines = vec![];
    if let Some(t) = i.timers.iter().find(|t| t["state"] == "running") {
        let left = (t["ends_at_ms"].as_i64().unwrap_or(i.now_ms) - i.now_ms).max(0) / 60_000;
        lines.push(format!(
            "{}: {left} min left",
            t["label"].as_str().unwrap_or("Timer")
        ));
    }
    if let Some(m) = &i.media {
        lines.push(format!("Playing {}", m["title"].as_str().unwrap_or("")));
    }
    if let Some(b) = i.sample("battery").filter(|b| b["present"] == true) {
        lines.push(format!(
            "Battery {:.0}%",
            b["percent"].as_f64().unwrap_or(0.0)
        ));
    }
    lines.truncate(rows(size));
    Face {
        kind: "list".into(),
        title: WEEKDAYS[l.weekday as usize].into(),
        value: format!("{} {}", l.day, MONTHS[l.month as usize - 1]),
        lines,
        needs: vec!["battery".into()],
        ..Face::default()
    }
}

pub(crate) fn face(widget: &str, size: &str, o: &Options, i: &Inputs) -> Option<Face> {
    let l = time::local(i.now_ms, i.offset_min);
    Some(match widget {
        "moon" => moon(i),
        "daylight" => daylight(&l, o, i),
        "word_of_day" => word_of_day(&l, size),
        "today" => today(&l, size, i),
        _ => return None,
    })
}
