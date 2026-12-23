//! Agenda faces: Up Next and Birthdays (calendar events a shell reports), On This Day (photo dates), Lyrics.

use serde_json::Value;

use crate::time::{self, MONTHS, WEEKDAYS};
use crate::{rows, Face, Inputs, Options};

fn text(value: &str, detail: &str) -> Face {
    Face {
        kind: "text".into(),
        value: value.into(),
        detail: detail.into(),
        ..Face::default()
    }
}

fn ms(e: &Value, k: &str) -> i64 {
    e[k].as_i64().unwrap_or(0)
}

/// "14:00" for today, "Thu 14:00" for another day (local time).
fn when(at_ms: i64, i: &Inputs) -> String {
    let l = time::local(at_ms, i.offset_min);
    let today = time::local(i.now_ms, i.offset_min).days;
    let hm = format!("{:02}:{:02}", l.hour, l.minute);
    if l.days == today {
        hm
    } else {
        format!("{} {hm}", &WEEKDAYS[l.weekday as usize][..3])
    }
}

/// "in 12 min", "in 2 h 5 min", "now".
pub fn countdown(start_ms: i64, now_ms: i64) -> String {
    let m = (start_ms - now_ms + 59_999).div_euclid(60_000);
    match m {
        m if m <= 0 => "now".into(),
        m if m < 60 => format!("in {m} min"),
        m if m % 60 == 0 => format!("in {} h", m / 60),
        m => format!("in {} h {} min", m / 60, m % 60),
    }
}

fn up_next(size: &str, i: &Inputs) -> Face {
    let timed: Vec<&Value> = i
        .calendar
        .iter()
        .filter(|e| e["all_day"] != true && ms(e, "end_ms") > i.now_ms)
        .collect();
    let Some(next) = timed.first() else {
        return text("Nothing coming up", "Events from your calendar show here");
    };
    let title = next["title"]
        .as_str()
        .filter(|t| !t.is_empty())
        .unwrap_or("Untitled event");
    Face {
        kind: "list".into(),
        value: title.into(),
        detail: format!(
            "{} · {}",
            countdown(ms(next, "start_ms"), i.now_ms),
            when(ms(next, "start_ms"), i)
        ),
        lines: timed
            .iter()
            .skip(1)
            .take(rows(size))
            .map(|e| {
                format!(
                    "{}  {}",
                    when(ms(e, "start_ms"), i),
                    e["title"].as_str().unwrap_or_default()
                )
            })
            .collect(),
        ..Face::default()
    }
}

fn birthdays(size: &str, i: &Inputs) -> Face {
    let list: Vec<String> = i
        .calendar
        .iter()
        .filter(|e| {
            e["title"]
                .as_str()
                .is_some_and(|t| t.to_lowercase().contains("birthday"))
        })
        .take(rows(size))
        .map(|e| {
            let l = time::local(ms(e, "start_ms"), i.offset_min);
            let day = format!("{} {}", &WEEKDAYS[l.weekday as usize][..3], l.day);
            format!("{day}  {}", e["title"].as_str().unwrap_or_default())
        })
        .collect();
    if list.is_empty() {
        return text("No birthdays soon", "Birthdays in your calendar show here");
    }
    Face {
        kind: "list".into(),
        value: list[0].clone(),
        lines: list,
        ..Face::default()
    }
}

/// A picture taken on this day (month and day) in an earlier year; newest year first.
fn on_this_day(i: &Inputs) -> Face {
    let today = time::local(i.now_ms, i.offset_min);
    let mut hits: Vec<(i64, &String)> = i
        .photo_dates
        .iter()
        .filter_map(|(path, at)| {
            let l = time::local(*at, i.offset_min);
            (l.month == today.month && l.day == today.day && l.year < today.year)
                .then_some((l.year, path))
        })
        .collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    let Some((year, path)) = hits.first() else {
        let date = format!("{} {}", today.day, MONTHS[today.month as usize - 1]);
        return text(
            "Nothing from this day",
            &format!("Photos from {date} in other years show here"),
        );
    };
    let ago = today.year - year;
    Face {
        kind: "image".into(),
        image: Some((*path).clone()),
        value: format!("{ago} year{} ago", if ago == 1 { "" } else { "s" }),
        detail: year.to_string(),
        ..Face::default()
    }
}

fn lyrics(size: &str, i: &Inputs) -> Face {
    let (Some(l), Some(m)) = (i.lyrics.as_ref(), i.media.as_ref()) else {
        return text("No lyrics", "Play a song and its lyrics show here");
    };
    if l["state"] != "found" {
        let why = match l["state"].as_str() {
            Some("fetching") => "Looking for lyrics…",
            _ => "No lyrics for this song",
        };
        return text(why, m["title"].as_str().unwrap_or_default());
    }
    let lines: Vec<&str> = l["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| x["text"].as_str().unwrap_or_default())
        .collect();
    let stamps: Vec<i64> = l["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| x["at_ms"].as_i64().unwrap_or(0))
        .collect();
    let playing = m["playing"] == true;
    let pos = m["position_ms"].as_i64().unwrap_or(0)
        + if playing {
            i.now_ms - m["position_at_ms"].as_i64().unwrap_or(i.now_ms)
        } else {
            0
        };
    let cur = if l["synced"] == true {
        stamps.iter().rposition(|t| *t <= pos)
    } else {
        None
    };
    let at = cur.unwrap_or(0);
    Face {
        kind: "list".into(),
        value: lines
            .get(at)
            .copied()
            .filter(|t| !t.is_empty())
            .unwrap_or("♪")
            .into(),
        detail: match (m["title"].as_str(), l["credit"].as_str()) {
            (t, Some(c)) if !c.is_empty() => format!("{} · {c}", t.unwrap_or_default()),
            (t, _) => t.unwrap_or_default().into(),
        },
        lines: lines
            .iter()
            .skip(at + 1)
            .take(rows(size))
            .map(|s| s.to_string())
            .collect(),
        live: playing,
        ..Face::default()
    }
}

pub(crate) fn face(widget: &str, size: &str, _o: &Options, i: &Inputs) -> Option<Face> {
    Some(match widget {
        "up_next" => up_next(size, i),
        "birthdays" => birthdays(size, i),
        "on_this_day" => on_this_day(i),
        "lyrics" => lyrics(size, i),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn countdowns() {
        use super::countdown;
        assert_eq!(countdown(0, 0), "now");
        assert_eq!(countdown(61_000, 0), "in 2 min");
        assert_eq!(countdown(3_600_000, 0), "in 1 h");
        assert_eq!(countdown(3_900_000, 0), "in 1 h 5 min");
    }
}
