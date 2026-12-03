//! dockplus CLI output: timers, clipboard items, presets, face unlock doctor (plain text, one line per thing).

use serde_json::Value;

fn fmt_ms(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// One line per item; secrets are masked, never printed.
pub fn print_clip(c: &Value) {
    let title = match c["secret"].as_str() {
        Some(kind) => format!("•••••• ({kind}, forgotten soon)"),
        None => c["title"].as_str().unwrap_or("").to_string(),
    };
    let pin = if c["pinboard"].is_null() { " " } else { "*" };
    println!(
        "{}{pin} {:<6} {:<24} {title}",
        c["id"].as_str().unwrap_or("?"),
        c["kind"].as_str().unwrap_or("?"),
        c["source_app"].as_str().unwrap_or("")
    );
}

pub fn print_timer(t: &Value) {
    let now = now_ms();
    let left = match t["ends_at_ms"].as_i64() {
        Some(end) => end - now,
        None => t["remaining_ms"].as_i64().unwrap_or(0),
    };
    println!(
        "{}  {:<8} {}  {}",
        t["id"].as_str().unwrap_or("?"),
        t["state"].as_str().unwrap_or("?"),
        fmt_ms(left),
        t["label"].as_str().unwrap_or("")
    );
}

/// Face unlock state and the Howdy doctor.
pub fn print_unlock(s: &Value) {
    let on = if s["on"] == true {
        "on"
    } else {
        "off (dockplus module on unlock)"
    };
    println!(
        "face unlock: {on}, {}",
        s["strictness"].as_str().unwrap_or("")
    );
    match s["ready"].as_bool() {
        Some(true) => println!("lock screen: ready"),
        _ => println!(
            "lock screen: not ready: {}",
            s["blocked_text"].as_str().unwrap_or("")
        ),
    }
    for c in s["checks"].as_array().into_iter().flatten() {
        let mark = if c["ok"] == true { "ok " } else { "-- " };
        println!(
            "  {mark}{}: {}",
            c["name"].as_str().unwrap_or(""),
            c["detail"].as_str().unwrap_or("")
        );
    }
}

/// Presets, with the current one marked; first run says so.
pub fn print_presets(s: &Value) {
    if s["first_run"] == true {
        println!("first run: pick one with `dockplus preset <id>` (or `keep`)");
    }
    for p in s["presets"].as_array().into_iter().flatten() {
        let cur = if p["id"] == s["current"] { "*" } else { " " };
        println!(
            "{cur} {:<10} {:<13} {}",
            p["id"].as_str().unwrap_or(""),
            p["name"].as_str().unwrap_or(""),
            p["blurb"].as_str().unwrap_or("")
        );
    }
}

pub fn print_stopwatch(s: &Value) {
    let run = s["started_at_ms"]
        .as_i64()
        .map_or(0, |t| (now_ms() - t).max(0) as u64);
    let ms = s["elapsed_ms"].as_u64().unwrap_or(0) + run;
    println!(
        "{}  {}.{}s",
        s["state"].as_str().unwrap_or(""),
        ms / 1000,
        ms % 1000 / 100
    );
    for (n, lap) in s["laps"].as_array().into_iter().flatten().enumerate() {
        println!(
            "  lap {}  {:.1}s",
            n + 1,
            lap.as_u64().unwrap_or(0) as f64 / 1000.0
        );
    }
}

pub fn print_todos(list: &Value) {
    for t in list.as_array().into_iter().flatten() {
        let mark = if t["done"] == true { "x" } else { " " };
        println!(
            "[{mark}] {}  {}",
            t["id"].as_str().unwrap_or(""),
            t["text"].as_str().unwrap_or("")
        );
    }
}
