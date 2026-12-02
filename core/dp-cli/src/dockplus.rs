//! dockplus CLI: `dockplus timer start 5m Tea`, `timer list`, `watch`, raw `call`. Talks to dockplusd.

use serde_json::{json, Value};

#[zbus::proxy(
    interface = "org.dockplus.Core1",
    default_service = "org.dockplus.Core1",
    default_path = "/org/dockplus/Core1"
)]
trait Core1 {
    fn call(&self, method: &str, args: &str) -> zbus::Result<String>;
    #[zbus(signal)]
    fn event(&self, topic: String, payload: String) -> zbus::Result<()>;
}

const USAGE: &str = "usage:
  dockplus timer start <duration> [label]   duration: 90s, 5m, 1h30m, 25 (= seconds)
  dockplus timer list|pause <id>|resume <id>|cancel <id>|dismiss <id>
  dockplus watch                            print core events
  dockplus call <method> [json]             raw API call";

/// "1h30m", "5m", "90s", "250ms", "25" (seconds) -> milliseconds.
fn parse_duration(s: &str) -> Option<u64> {
    if let Ok(secs) = s.parse::<u64>() {
        return Some(secs * 1000);
    }
    let (mut total, mut num) = (0u64, String::new());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        let n: u64 = num.parse().ok()?;
        num.clear();
        total += match c {
            'h' => n * 3_600_000,
            'm' if chars.peek() == Some(&'s') => {
                chars.next();
                n
            }
            'm' => n * 60_000,
            's' => n * 1000,
            _ => return None,
        };
    }
    (num.is_empty() && total > 0).then_some(total)
}

fn fmt_ms(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn print_timer(t: &Value) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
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

fn run(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
    let p = Core1ProxyBlocking::new(&conn).map_err(|e| e.to_string())?;
    let call = |m: &str, v: Value| -> Result<Value, String> {
        let out = p
            .call(m, &v.to_string())
            .map_err(|e| format!("{e}\n(is dockplusd running? `just daemon`)"))?;
        serde_json::from_str(&out).map_err(|e| e.to_string())
    };
    match a.as_slice() {
        ["timer", "start", dur, label @ ..] => {
            let ms = parse_duration(dur).ok_or(format!("bad duration: {dur}"))?;
            let label = if label.is_empty() {
                "Timer".to_string()
            } else {
                label.join(" ")
            };
            print_timer(&call(
                "timer.start",
                json!({"label": label, "duration_ms": ms, "surface": "cli"}),
            )?);
        }
        ["timer", "list"] => {
            for t in call("timer.list", json!({}))?
                .as_array()
                .into_iter()
                .flatten()
            {
                print_timer(t);
            }
        }
        ["timer", verb @ ("pause" | "resume"), id] => {
            print_timer(&call(&format!("timer.{verb}"), json!({"id": id}))?)
        }
        ["timer", verb @ ("cancel" | "dismiss"), id] => {
            call(&format!("timer.{verb}"), json!({"id": id}))?;
        }
        ["call", method, rest @ ..] => {
            let v: Value =
                serde_json::from_str(rest.first().unwrap_or(&"{}")).map_err(|e| e.to_string())?;
            println!("{}", call(method, v)?);
        }
        ["watch"] => {
            for sig in p.receive_event().map_err(|e| e.to_string())? {
                if let Ok(a) = sig.args() {
                    println!("{} {}", a.topic, a.payload);
                }
            }
        }
        _ => return Err(USAGE.to_string()),
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::parse_duration;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("25"), Some(25_000));
        assert_eq!(parse_duration("90s"), Some(90_000));
        assert_eq!(parse_duration("5m"), Some(300_000));
        assert_eq!(parse_duration("1h30m"), Some(5_400_000));
        assert_eq!(parse_duration("250ms"), Some(250));
        assert_eq!(parse_duration("5x"), None);
        assert_eq!(parse_duration("5m3"), None);
        assert_eq!(parse_duration("0s"), None);
    }
}
