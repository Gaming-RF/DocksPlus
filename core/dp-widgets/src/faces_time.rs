//! Time faces: clocks, calendar month, weekend, year dots, progress, countdown.

use crate::time::{self, Local, MONTHS, WEEKDAYS};
use crate::{opt, Cell, Face, Inputs, Options};

fn clock_style(widget: &str) -> Option<&'static str> {
    Some(match widget {
        "clock" => "analog",
        "sky_clock" => "sky",
        "numerals_clock" => "numerals",
        "day_night" => "day_night",
        "minimal_clock" => "minimal",
        "digital_clock" => "digital",
        "flip_clock" => "flip",
        "modular_clock" => "modular",
        _ => return None,
    })
}

pub(crate) fn date_line(l: &Local) -> String {
    format!(
        "{} {} {}",
        WEEKDAYS[l.weekday as usize],
        l.day,
        MONTHS[l.month as usize - 1]
    )
}

/// A world clock: option "offset" (minutes from UTC) overrides the local offset.
fn clock(style: &str, size: &str, o: &Options, i: &Inputs) -> Face {
    let off = opt(o, "offset")
        .and_then(|v| v.parse().ok())
        .unwrap_or(i.offset_min);
    let l = time::local(i.now_ms, off);
    let mut lines = vec![];
    if size != "S" {
        lines.push(date_line(&l));
    }
    if style == "day_night" || style == "sky" {
        lines.push(if (6..18).contains(&l.hour) {
            "Day".into()
        } else {
            "Night".into()
        });
    }
    Face {
        kind: "clock".into(),
        style: style.into(),
        value: format!("{:02}:{:02}", l.hour, l.minute),
        detail: if size == "S" {
            String::new()
        } else {
            date_line(&l)
        },
        // Hand angles: fraction of the day (shells tick from here on their own).
        progress: Some(l.secs as f64 / 86_400.0),
        lines,
        ..Face::default()
    }
}

fn calendar_month(l: &Local, size: &str) -> Face {
    let first = time::days_from(l.year, l.month, 1);
    let lead = (first + 3).rem_euclid(7) as usize; // Monday first
    let mut cells: Vec<Cell> = ["M", "T", "W", "T", "F", "S", "S"]
        .iter()
        .map(|d| Cell {
            label: d.to_string(),
            mark: 1,
        })
        .collect();
    cells.extend((0..lead).map(|_| Cell {
        label: String::new(),
        mark: 0,
    }));
    for d in 1..=time::month_len(l.year, l.month) {
        let wd = (lead + d as usize - 1) % 7;
        let mark = if d == l.day {
            2
        } else if wd >= 5 {
            1
        } else {
            0
        };
        cells.push(Cell {
            label: d.to_string(),
            mark,
        });
    }
    Face {
        kind: "grid".into(),
        title: if size == "S" {
            MONTHS[l.month as usize - 1][..3].to_string()
        } else {
            format!("{} {}", MONTHS[l.month as usize - 1], l.year)
        },
        cols: 7,
        cells,
        detail: if size == "L" {
            date_line(l)
        } else {
            String::new()
        },
        ..Face::default()
    }
}

fn year_dots(l: &Local, size: &str) -> Face {
    let start = time::days_from(l.year, 1, 1);
    let n = time::year_len(l.year) as i64;
    let today = l.days - start;
    let cells = (0..n)
        .map(|d| Cell {
            label: String::new(),
            mark: if d < today {
                3
            } else if d == today {
                2
            } else {
                0
            },
        })
        .collect();
    let left = n - today - 1;
    Face {
        kind: "grid".into(),
        cols: match size {
            "S" => 19,
            "M" => 37,
            _ => 21,
        },
        cells,
        value: format!("{}%", (today * 100) / n),
        detail: format!("{left} days left in {}", l.year),
        ..Face::default()
    }
}

/// Day, week, month and year done, as bars.
fn progress(l: &Local, size: &str) -> Face {
    let day = l.secs as f64 / 86_400.0;
    let week = (l.weekday as f64 + day) / 7.0;
    let month = (l.day as f64 - 1.0 + day) / time::month_len(l.year, l.month) as f64;
    let year =
        ((l.days - time::days_from(l.year, 1, 1)) as f64 + day) / time::year_len(l.year) as f64;
    let all = [
        ("Day", day),
        ("Week", week),
        ("Month", month),
        ("Year", year),
    ];
    let shown = if size == "S" { &all[..2] } else { &all[..] };
    Face {
        kind: "bars".into(),
        // 0.1 % steps (86 s of a day) are below a pixel; finer values would change the face on every fetch.
        bars: shown
            .iter()
            .map(|(_, v)| (v * 1000.0).round() / 1000.0)
            .collect(),
        lines: shown
            .iter()
            .map(|(n, v)| format!("{n} {:.0}%", v * 100.0))
            .collect(),
        ..Face::default()
    }
}

fn countdown(l: &Local, o: &Options) -> Face {
    let Some(target) = opt(o, "date").and_then(time::parse_date) else {
        return Face {
            kind: "text".into(),
            value: "Set a date".into(),
            detail: "Option date = YYYY-MM-DD".into(),
            ..Face::default()
        };
    };
    let left = target - l.days;
    let (y, m, d) = time::civil(target);
    Face {
        kind: "figure".into(),
        value: match left {
            0 => "Today".into(),
            1 => "1 day".into(),
            n if n < 0 => format!("{} days ago", -n),
            n => format!("{n} days"),
        },
        detail: format!("{d} {} {y}", MONTHS[m as usize - 1]),
        ..Face::default()
    }
}

fn weekend(l: &Local) -> Face {
    let value = match l.weekday {
        5 | 6 => "It's the weekend".to_string(),
        4 => "Tomorrow".to_string(),
        w => format!("{} days", 5 - w),
    };
    Face {
        kind: "ring".into(),
        value,
        detail: "until the weekend".into(),
        progress: Some(((l.weekday as f64 + l.secs as f64 / 86_400.0) / 5.0).min(1.0)),
        ..Face::default()
    }
}

pub(crate) fn face(widget: &str, size: &str, o: &Options, i: &Inputs) -> Option<Face> {
    if let Some(style) = clock_style(widget) {
        return Some(clock(style, size, o, i));
    }
    let l = time::local(i.now_ms, i.offset_min);
    Some(match widget {
        "calendar_month" => calendar_month(&l, size),
        "year_dots" => year_dots(&l, size),
        "progress" => progress(&l, size),
        "countdown" => countdown(&l, o),
        "weekend" => weekend(&l),
        _ => return None,
    })
}
