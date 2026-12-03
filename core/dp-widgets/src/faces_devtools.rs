//! Developer tool faces: Git, Endpoints, GitHub, Reviews, GitHub Actions, Contributions, Commands (results of jobs).

use serde_json::{json, Value};

use crate::faces_hardware::ago;
use crate::jobs::{self, key, Job};
use crate::{action, opt, rows, Cell, Face, Inputs, Options};

fn text(value: &str, detail: &str) -> Face {
    Face {
        kind: "text".into(),
        value: value.into(),
        detail: detail.into(),
        ..Face::default()
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}

fn n(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}

/// The cached result of a job; Err(face) while waiting or on error.
fn result<'a>(i: &'a Inputs, j: &Job) -> Result<&'a Value, Box<Face>> {
    match i.jobs.get(&j.key()) {
        None => Err(Box::new(text("Loading…", ""))),
        Some(v) if v.get("error").is_some() => Err(Box::new(text(
            gh_hint(s(v, "error"), j.kind),
            s(v, "error"),
        ))),
        Some(v) => Ok(v),
    }
}

fn gh_hint(err: &str, kind: &str) -> &'static str {
    match (kind, err) {
        ("gh" | "gh_contrib", e) if e.contains("not installed") => "Install the GitHub CLI (gh)",
        ("gh" | "gh_contrib", e) if e.contains("auth") || e.contains("401") => "Run: gh auth login",
        _ => "Could not load",
    }
}

fn git(size: &str, o: &Options, i: &Inputs) -> Face {
    let js = jobs::for_widget("git", o);
    let Some(first) = js.first() else {
        return text("Set a repository", "Option path = /path/to/repo");
    };
    let repo = match result(i, first) {
        Ok(v) => v,
        Err(f) => return *f,
    };
    let state = |v: &Value| {
        let mut p = vec![];
        if n(v, "ahead") > 0 {
            p.push(format!("↑{}", n(v, "ahead")))
        }
        if n(v, "behind") > 0 {
            p.push(format!("↓{}", n(v, "behind")))
        }
        match n(v, "changed") + n(v, "untracked") {
            0 => p.push("clean".into()),
            c => p.push(format!("{c} changed")),
        }
        p.join(" ")
    };
    let lines = if js.len() == 1 {
        let mut l = vec![format!(
            "{} changed · {} untracked",
            n(repo, "changed"),
            n(repo, "untracked")
        )];
        if !s(repo, "subject").is_empty() {
            l.push(format!(
                "{} · {}",
                s(repo, "subject"),
                ago(n(repo, "last_ms"), i.now_ms)
            ));
        }
        l
    } else {
        js.iter()
            .filter_map(|j| i.jobs.get(&j.key()).filter(|v| v.get("error").is_none()))
            .map(|v| format!("{}  {}  {}", s(v, "name"), s(v, "branch"), state(v)))
            .collect()
    };
    Face {
        kind: "list".into(),
        value: format!("{} {}", s(repo, "branch"), state(repo)),
        detail: s(repo, "name").into(),
        lines: lines.into_iter().take(rows(size)).collect(),
        ..Face::default()
    }
}

fn endpoints(size: &str, o: &Options, i: &Inputs) -> Face {
    let js = jobs::for_widget("endpoints", o);
    if js.is_empty() {
        return text("Add URLs to check", "Option urls = https://…, https://…");
    }
    let got: Vec<(&Job, &Value)> = js
        .iter()
        .filter_map(|j| i.jobs.get(&j.key()).map(|v| (j, v)))
        .collect();
    if got.is_empty() {
        return text("Checking…", "");
    }
    let down = got.iter().filter(|(_, v)| v["ok"] != true).count();
    let host = |u: &str| {
        u.split("://")
            .nth(1)
            .unwrap_or(u)
            .trim_end_matches('/')
            .to_string()
    };
    Face {
        kind: "list".into(),
        value: if down == 0 {
            format!("All {} up", got.len())
        } else {
            format!("{down} down")
        },
        detail: "Endpoints".into(),
        lines: got
            .iter()
            .take(rows(size))
            .map(|(j, v)| match v["ok"] == true {
                true => format!("● {}  {} · {} ms", host(&j.arg), n(v, "status"), n(v, "ms")),
                false if n(v, "status") > 0 => format!("○ {}  {}", host(&j.arg), n(v, "status")),
                false => format!("○ {}  {}", host(&j.arg), s(v, "error")),
            })
            .collect(),
        ..Face::default()
    }
}

/// "owner/repo#12 Title" from a search item.
fn issue_line(it: &Value) -> String {
    let repo = s(it, "repository_url")
        .rsplit('/')
        .take(2)
        .collect::<Vec<_>>();
    let repo = repo.iter().rev().copied().collect::<Vec<_>>().join("/");
    format!("{repo}#{} {}", n(it, "number"), s(it, "title"))
}

fn github(size: &str, i: &Inputs) -> Face {
    let js = jobs::for_widget("github", &[]);
    let notes = match result(i, &js[0]) {
        Ok(v) => v,
        Err(f) => return *f,
    };
    let list: Vec<&Value> = notes
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let prs = i
        .jobs
        .get(&js[1].key())
        .map(|v| n(v, "total_count"))
        .unwrap_or(0);
    let mut lines: Vec<String> = list
        .iter()
        .map(|x| s(&x["subject"], "title").to_string())
        .collect();
    lines.truncate(rows(size).saturating_sub(1));
    lines.push(format!(
        "{prs} open pull request{}",
        if prs == 1 { "" } else { "s" }
    ));
    Face {
        kind: "list".into(),
        value: match list.len() {
            0 => "No notifications".into(),
            1 => "1 notification".into(),
            c => format!("{c} notifications"),
        },
        detail: "GitHub".into(),
        lines,
        ..Face::default()
    }
}

fn reviews(size: &str, i: &Inputs) -> Face {
    let v = match result(i, &jobs::for_widget("reviews", &[])[0]) {
        Ok(v) => v,
        Err(f) => return *f,
    };
    let total = n(v, "total_count");
    Face {
        kind: "list".into(),
        value: match total {
            0 => "Nothing to review".into(),
            c => format!("{c} to review"),
        },
        detail: "Review requests".into(),
        lines: v["items"]
            .as_array()
            .into_iter()
            .flatten()
            .take(rows(size))
            .map(issue_line)
            .collect(),
        ..Face::default()
    }
}

fn run_mark(r: &Value) -> &'static str {
    match (s(r, "status"), s(r, "conclusion")) {
        ("completed", "success") => "✓",
        ("completed", "skipped" | "neutral") => "–",
        ("completed", _) => "✗",
        _ => "●",
    }
}

fn gh_actions(size: &str, o: &Options, i: &Inputs) -> Face {
    let js = jobs::for_widget("gh_actions", o);
    let Some(j) = js.first() else {
        return text("Set a repository", "Option repo = owner/name");
    };
    let v = match result(i, j) {
        Ok(v) => v,
        Err(f) => return *f,
    };
    let runs: Vec<&Value> = v["workflow_runs"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let Some(last) = runs.first() else {
        return text("No workflow runs", opt(o, "repo").unwrap_or_default());
    };
    let state = match run_mark(last) {
        "✓" => "Passing",
        "✗" => "Failing",
        "●" => "Running",
        _ => "Skipped",
    };
    Face {
        kind: "list".into(),
        value: format!("{} {state}", run_mark(last)),
        detail: opt(o, "repo").unwrap_or_default().into(),
        lines: runs
            .iter()
            .take(rows(size))
            .map(|r| format!("{} {} · {}", run_mark(r), s(r, "name"), s(r, "head_branch")))
            .collect(),
        ..Face::default()
    }
}

fn gh_contrib(size: &str, i: &Inputs) -> Face {
    let v = match result(i, &jobs::for_widget("gh_contrib", &[])[0]) {
        Ok(v) => v,
        Err(f) => return *f,
    };
    let cal = &v["data"]["viewer"]["contributionsCollection"]["contributionCalendar"];
    let weeks: Vec<&Value> = cal["weeks"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let keep = match size {
        "S" => 12,
        "M" => 26,
        _ => 53,
    };
    let shown = &weeks[weeks.len().saturating_sub(keep)..];
    let mut cells = vec![];
    for day in 0..7 {
        for w in shown {
            let c = w["contributionDays"]
                .get(day)
                .map(|d| n(d, "contributionCount"));
            cells.push(Cell {
                label: String::new(),
                mark: match c {
                    None => 1,
                    Some(0) => 1,
                    Some(1..=3) => 0,
                    Some(_) => 3,
                },
            });
        }
    }
    Face {
        kind: "grid".into(),
        value: format!("{} contributions", n(cal, "totalContributions")),
        detail: "in the last year".into(),
        cells,
        cols: shown.len() as u32,
        ..Face::default()
    }
}

fn commands(size: &str, o: &Options, i: &Inputs) -> Face {
    let list = jobs::commands(o);
    if list.is_empty() {
        return text("Add commands", "Option commands: one per line");
    }
    let lines = list
        .iter()
        .take(rows(size))
        .map(|c| match i.jobs.get(&key("shell", c)) {
            Some(v) if v["running"] == true => format!("● {c}  running…"),
            Some(v) => format!(
                "{} {c}  {}",
                if n(v, "code") == 0 { "✓" } else { "✗" },
                ago(n(v, "at_ms"), i.now_ms)
            ),
            None => format!("▷ {c}"),
        })
        .collect();
    Face {
        kind: "list".into(),
        value: "Commands".into(),
        detail: "Click to run the first".into(),
        lines,
        actions: list
            .iter()
            .enumerate()
            .map(|(k, c)| {
                action(
                    &format!("Run: {c}"),
                    "widgets.run_command",
                    json!({ "id": i.instance, "index": k }),
                )
            })
            .collect(),
        ..Face::default()
    }
}

pub(crate) fn face(widget: &str, size: &str, o: &Options, i: &Inputs) -> Option<Face> {
    Some(match widget {
        "git" => git(size, o, i),
        "endpoints" => endpoints(size, o, i),
        "github" => github(size, i),
        "reviews" => reviews(size, i),
        "gh_actions" => gh_actions(size, o, i),
        "gh_contrib" => gh_contrib(size, i),
        "commands" => commands(size, o, i),
        _ => return None,
    })
}
