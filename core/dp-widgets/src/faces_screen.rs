//! Screen time faces: Screen Time, Week, Categories, Breaks, App Time, Most Used, Focus Time (focus stretches, local).

use crate::screen::{self, Use};
use crate::time::{self, WEEKDAYS};
use crate::{opt, rows, Face, Inputs, Options};

/// A pause this long counts as a break.
const BREAK_MS: i64 = 5 * 60_000;
const DAY: i64 = 86_400_000;

fn midnight(i: &Inputs) -> i64 {
    let l = time::local(i.now_ms, i.offset_min);
    i.now_ms - l.secs * 1000 - i.now_ms.rem_euclid(1000)
}

fn empty(value: &str) -> Face {
    Face {
        kind: "text".into(),
        value: value.into(),
        detail: "Screen time is kept on this computer only".into(),
        ..Face::default()
    }
}

fn screen_time(size: &str, i: &Inputs) -> Face {
    let a = midnight(i);
    let apps = screen::per_app(&i.usage, a, i.now_ms);
    let Some(top) = apps.first() else {
        return empty("No screen time yet today");
    };
    Face {
        kind: if size == "S" {
            "figure".into()
        } else {
            "bars".into()
        },
        value: screen::dur(screen::total(&i.usage, a, i.now_ms)),
        detail: "today".into(),
        bars: apps
            .iter()
            .take(rows(size))
            .map(|x| x.3 as f64 / top.3 as f64)
            .collect(),
        lines: apps
            .iter()
            .take(rows(size))
            .map(|x| format!("{}  {}", x.1, screen::short(x.3)))
            .collect(),
        ..Face::default()
    }
}

fn week(size: &str, i: &Inputs) -> Face {
    let today = midnight(i);
    let days: Vec<(i64, i64)> = (0..7)
        .rev()
        .map(|k| {
            let a = today - k * DAY;
            (a, screen::total(&i.usage, a, (a + DAY).min(i.now_ms)))
        })
        .collect();
    let max = days.iter().map(|d| d.1).max().unwrap_or(0);
    if max == 0 {
        return empty("No screen time this week");
    }
    let used: Vec<i64> = days.iter().map(|d| d.1).filter(|ms| *ms > 0).collect();
    // The average covers 7 days; the bars the latest days that fit the card.
    let shown = &days[7 - rows(size).min(7)..];
    Face {
        kind: "bars".into(),
        value: format!(
            "{} a day",
            screen::dur(used.iter().sum::<i64>() / used.len() as i64)
        ),
        detail: "average, last 7 days".into(),
        bars: shown.iter().map(|d| d.1 as f64 / max as f64).collect(),
        lines: shown
            .iter()
            .map(|(a, ms)| {
                let wd = time::local(*a + DAY / 2, i.offset_min).weekday as usize;
                format!("{}  {}", &WEEKDAYS[wd][..3], screen::short(*ms))
            })
            .collect(),
        ..Face::default()
    }
}

fn categories(size: &str, i: &Inputs) -> Face {
    let a = midnight(i);
    let cats = screen::per_category(&i.usage, a, i.now_ms);
    let Some(top) = cats.first() else {
        return empty("No screen time yet today");
    };
    Face {
        kind: "bars".into(),
        value: screen::category_name(&top.0).into(),
        detail: format!("most of today · {}", screen::dur(top.1)),
        bars: cats
            .iter()
            .take(rows(size))
            .map(|c| c.1 as f64 / top.1 as f64)
            .collect(),
        lines: cats
            .iter()
            .take(rows(size))
            .map(|c| format!("{}  {}", screen::category_name(&c.0), screen::short(c.1)))
            .collect(),
        ..Face::default()
    }
}

fn breaks(i: &Inputs) -> Face {
    let a = midnight(i);
    let runs = screen::runs(&i.usage, a, i.now_ms, BREAK_MS, |_| true);
    let Some(last) = runs.last() else {
        return empty("No screen time yet today");
    };
    let taken = runs.len() - 1;
    let on_break = i.now_ms - last.1 >= BREAK_MS;
    Face {
        kind: "figure".into(),
        value: if on_break {
            "On a break".into()
        } else {
            screen::dur(i.now_ms - last.0)
        },
        detail: if on_break {
            format!("for {}", screen::dur(i.now_ms - last.1))
        } else {
            "since your last break".into()
        },
        lines: vec![match taken {
            0 => "No breaks yet today".into(),
            1 => "1 break today".into(),
            n => format!("{n} breaks today"),
        }],
        progress: (!on_break).then(|| ((i.now_ms - last.0) as f64 / 3_600_000.0).min(1.0)),
        ..Face::default()
    }
}

/// Option "app": an app id or part of its name; default the app in use now.
fn app_time(o: &Options, i: &Inputs) -> Face {
    let a = midnight(i);
    let want = opt(o, "app").map(str::to_lowercase);
    let pick: Option<&Use> =
        match &want {
            Some(w) => i.usage.iter().rev().find(|u| {
                u.app_id.to_lowercase() == *w || u.name.to_lowercase().contains(w.as_str())
            }),
            None => i.usage.last(),
        };
    let Some(u) = pick else {
        return empty("Set an app in the widget's options");
    };
    let mine: Vec<Use> = i
        .usage
        .iter()
        .filter(|x| x.app_id == u.app_id)
        .cloned()
        .collect();
    let today = screen::total(&mine, a, i.now_ms);
    let week = screen::total(&mine, a - 6 * DAY, i.now_ms);
    Face {
        kind: "figure".into(),
        value: screen::dur(today),
        detail: format!("{} today", u.name),
        lines: vec![format!("{} in 7 days", screen::dur(week))],
        ..Face::default()
    }
}

fn most_used(size: &str, i: &Inputs) -> Face {
    let a = midnight(i) - 6 * DAY;
    let apps = screen::per_app(&i.usage, a, i.now_ms);
    let Some(top) = apps.first() else {
        return empty("No screen time this week");
    };
    Face {
        kind: "list".into(),
        value: top.1.clone(),
        detail: format!("{} this week", screen::dur(top.3)),
        lines: apps
            .iter()
            .skip(1)
            .take(rows(size))
            .map(|x| format!("{}  {}", x.1, screen::short(x.3)))
            .collect(),
        ..Face::default()
    }
}

/// Option "goal" in hours (default 4): time in work categories today.
fn focus_time(o: &Options, i: &Inputs) -> Face {
    let a = midnight(i);
    let goal = opt(o, "goal")
        .and_then(|g| g.parse::<f64>().ok())
        .filter(|g| *g > 0.0)
        .unwrap_or(4.0);
    let runs = screen::runs(&i.usage, a, i.now_ms, 2 * 60_000, |u| {
        screen::is_work(&u.category)
    });
    let total: i64 = runs.iter().map(|r| r.2).sum();
    let longest = runs.iter().map(|r| r.2).max().unwrap_or(0);
    Face {
        kind: "ring".into(),
        value: screen::short(total),
        detail: format!("focused today · goal {goal} h"),
        progress: Some((total as f64 / (goal * 3_600_000.0)).min(1.0)),
        lines: if longest > 0 {
            vec![format!("Longest stretch {}", screen::dur(longest))]
        } else {
            vec![]
        },
        ..Face::default()
    }
}

pub(crate) fn face(widget: &str, size: &str, o: &Options, i: &Inputs) -> Option<Face> {
    Some(match widget {
        "screen_time" => screen_time(size, i),
        "screen_time_week" => week(size, i),
        "categories" => categories(size, i),
        "breaks" => breaks(i),
        "app_time" => app_time(o, i),
        "most_used" => most_used(size, i),
        "focus_time" => focus_time(o, i),
        _ => return None,
    })
}
