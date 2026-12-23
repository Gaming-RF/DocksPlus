//! dockplus CLI: timers, modules, presets, menu bar items, clipboard, unlock doctor, provider samples, `watch`, raw `call`. Talks to dockplusd.

mod cli_lyrics;
mod cli_print;

use cli_print::{now_ms, print_clip, print_presets, print_timer, print_unlock};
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
  dockplus stopwatch start|pause|lap|reset|show
  dockplus todo list | add <text> | done <id> | undo <id> | delete <id> | clear
  dockplus screentime [hours] | clear        time per app in the last [24] hours
  dockplus timer list|pause <id>|resume <id>|cancel <id>|dismiss <id>
  dockplus module list|on <id>|off <id>
  dockplus menubar items [id...]            show, or set, the menu bar items in order
  dockplus clipboard list [query]           newest first, or best match
  dockplus clipboard add [text]             text, or stdin when omitted
  dockplus clipboard forget <id>|clear hour|today|all|pause <minutes>|resume
  dockplus lyrics [key|forget-key]          where lyrics come from; key reads your Spicy Lyrics key from stdin
  dockplus provider <id> [count]            print samples (cpu, memory, processes, disk, net)
  dockplus preset [list|<id>|keep]          persona presets (first run), or apply one
  dockplus unlock [doctor|strictness <relaxed|standard|strict>]   face unlock state + Howdy checks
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
        ["stopwatch", verb @ ("start" | "pause" | "lap" | "reset" | "show")] => {
            let m = if *verb == "show" {
                "stopwatch.state".into()
            } else {
                format!("stopwatch.{verb}")
            };
            cli_print::print_stopwatch(&call(&m, json!({}))?);
        }
        ["screentime", "clear"] => {
            call("screentime.clear", json!({}))?;
        }
        ["screentime", hours @ ..] if hours.len() <= 1 => {
            let h: i64 = hours
                .first()
                .map_or(Ok(24), |h| h.parse())
                .map_err(|_| USAGE.to_string())?;
            for a in call(
                "screentime.apps",
                json!({"since_ms": now_ms() - h * 3_600_000}),
            )?
            .as_array()
            .into_iter()
            .flatten()
            {
                let m = a["ms"].as_i64().unwrap_or(0) / 60_000;
                println!(
                    "{:>3}h {:02}m  {}  ({})",
                    m / 60,
                    m % 60,
                    a["name"].as_str().unwrap_or(""),
                    a["category"].as_str().unwrap_or("")
                );
            }
        }
        ["todo", "list"] => cli_print::print_todos(&call("todo.list", json!({}))?),
        ["todo", "add", text @ ..] if !text.is_empty() => {
            println!(
                "{}",
                call("todo.add", json!({"text": text.join(" ")}))?["id"]
                    .as_str()
                    .unwrap_or("")
            );
        }
        ["todo", verb @ ("done" | "undo"), id] => {
            call("todo.set_done", json!({"id": id, "done": *verb == "done"}))?;
        }
        ["todo", "delete", id] => {
            call("todo.delete", json!({"id": id}))?;
        }
        ["todo", "clear"] => {
            call("todo.clear_done", json!({}))?;
        }
        ["module", "list"] => {
            for m in call("module.list", json!({}))?
                .as_array()
                .into_iter()
                .flatten()
            {
                let on = if m["on"] == true { "on " } else { "off" };
                println!("{on}  {}", m["id"].as_str().unwrap_or("?"));
            }
        }
        ["module", verb @ ("on" | "off"), id] => {
            call("module.set", json!({"id": id, "on": *verb == "on"}))?;
        }
        ["menubar", "items"] => println!("{}", call("menubar.items", json!({}))?),
        ["menubar", "items", ids @ ..] => {
            println!("{}", call("menubar.set_items", json!({ "items": ids }))?)
        }
        ["clipboard", "list", query @ ..] => {
            let q = json!({"query": query.join(" "), "filter": "all", "limit": 50});
            for c in call("clipboard.list", q)?.as_array().into_iter().flatten() {
                print_clip(c);
            }
        }
        ["clipboard", "add", text @ ..] => {
            let text = if text.is_empty() {
                std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?
            } else {
                text.join(" ")
            };
            let args = json!({"text": text, "files": [], "image_png_b64": null, "types": ["text/plain"], "source_app": "dockplus-cli"});
            match call("clipboard.add", args)? {
                Value::Null => println!("not stored (module off, paused, or secret source)"),
                c => print_clip(&c),
            }
        }
        ["lyrics", rest @ ..] => cli_lyrics::run(rest, call)?,
        ["clipboard", "forget", id] => {
            call("clipboard.forget", json!({"id": id}))?;
        }
        ["clipboard", "clear", range @ ("hour" | "today" | "all")] => {
            println!(
                "{} forgotten",
                call("clipboard.clear", json!({"range": range}))?
            )
        }
        ["clipboard", "pause", minutes] => {
            let m: i64 = minutes
                .parse()
                .map_err(|_| format!("bad minutes: {minutes}"))?;
            println!(
                "{}",
                call(
                    "clipboard.pause",
                    json!({"until_ms": now_ms() + m * 60_000})
                )?
            );
        }
        ["clipboard", "resume"] => {
            println!("{}", call("clipboard.pause", json!({"until_ms": null}))?)
        }
        ["provider", id, count @ ..] => {
            let n: usize = count.first().and_then(|c| c.parse().ok()).unwrap_or(1);
            let topic = format!("provider.{id}");
            let events = p.receive_event().map_err(|e| e.to_string())?;
            call(
                "provider.watch",
                json!({"provider": id, "surface": "cli", "on": true}),
            )?;
            let mut seen = 0;
            for sig in events {
                match sig.args() {
                    Ok(a) if a.topic == topic => {
                        println!("{}", a.payload);
                        seen += 1;
                        if seen >= n {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            call(
                "provider.watch",
                json!({"provider": id, "surface": "cli", "on": false}),
            )?;
        }
        ["unlock", rest @ ..] => {
            let s = match rest {
                [] | ["doctor"] => call("unlock.state", json!({}))?,
                ["strictness", level] => call("unlock.set", json!({ "strictness": level }))?,
                _ => return Err(USAGE.to_string()),
            };
            print_unlock(&s);
        }
        ["preset"] | ["preset", "list"] => {
            let s = call("preset.state", json!({}))?;
            print_presets(&s);
        }
        ["preset", id] => {
            let s = call("preset.apply", json!({ "id": id }))?;
            print_presets(&s);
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
