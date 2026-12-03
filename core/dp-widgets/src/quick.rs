//! Dock quick tools (Calculator, Converter, Timestamp, Generator, Text Tools, QR Code, Emoji): text in, lines out.

use serde::{Deserialize, Serialize};

use crate::calc;
use crate::quick_text;
use crate::time;

/// One answer line: click copies `value`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolLine {
    pub label: String,
    pub value: String,
}

/// Matches `type.ToolOutput`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ToolOutput {
    pub lines: Vec<ToolLine>,
    /// QR modules, one string per row ('#' dark, ' ' light); empty for other tools.
    pub qr: Vec<String>,
    /// Why there is no answer ("" when there is one, or when the input is empty).
    pub error: String,
}

pub const TOOLS: &[&str] = &[
    "calculator",
    "converter",
    "timestamp",
    "generator",
    "text_tools",
    "qr_code",
    "emoji",
];

pub fn line(label: impl Into<String>, value: impl Into<String>) -> ToolLine {
    ToolLine {
        label: label.into(),
        value: value.into(),
    }
}

fn err(e: impl Into<String>) -> ToolOutput {
    ToolOutput {
        error: e.into(),
        ..Default::default()
    }
}

fn lines(v: Vec<ToolLine>) -> ToolOutput {
    ToolOutput {
        lines: v,
        ..Default::default()
    }
}

/// Runs `tool` on `input`. `random` feeds the generator (the caller reads the OS's random source).
pub fn run(tool: &str, input: &str, now_ms: i64, offset_min: i64, random: &[u8]) -> ToolOutput {
    let input = input.trim();
    match tool {
        "calculator" if input.is_empty() => ToolOutput::default(),
        "calculator" => match calc::eval(input) {
            Ok(v) => lines(vec![line("=", calc::show(v))]),
            Err(e) => err(e),
        },
        "converter" => convert(input),
        "timestamp" => timestamp(input, now_ms, offset_min),
        "generator" => lines(quick_text::generate(input, random)),
        "text_tools" => lines(quick_text::text_tools(input)),
        "qr_code" => quick_text::qr(input).map_or_else(err, |qr| ToolOutput {
            qr,
            ..Default::default()
        }),
        "emoji" => lines(quick_text::emoji(input)),
        _ => err(format!("unknown tool {tool}")),
    }
}

#[derive(Deserialize)]
struct Unit {
    id: String,
    name: String,
    factor: f64,
}
#[derive(Deserialize)]
struct Group {
    group: String,
    units: Vec<Unit>,
}
#[derive(Deserialize)]
struct Units {
    unit: Vec<Group>,
}

fn units() -> Units {
    toml::from_str(include_str!("../../../catalog/units.toml")).expect("catalog/units.toml")
}

/// Temperature to and from kelvin; everything else by factor.
fn to_base(g: &str, u: &Unit, v: f64) -> f64 {
    match (g, u.id.as_str()) {
        ("Temperature", "c") => v + 273.15,
        ("Temperature", "f") => (v - 32.0) * 5.0 / 9.0 + 273.15,
        _ => v * u.factor,
    }
}

fn from_base(g: &str, u: &Unit, v: f64) -> f64 {
    match (g, u.id.as_str()) {
        ("Temperature", "c") => v - 273.15,
        ("Temperature", "f") => (v - 273.15) * 9.0 / 5.0 + 32.0,
        _ => v / u.factor,
    }
}

/// "5 km", "5km in mi", "100 f to c": the value in every unit of its group, or in the one asked for.
fn convert(input: &str) -> ToolOutput {
    if input.is_empty() {
        return ToolOutput::default();
    }
    let s = input.to_lowercase();
    let split = s
        .find(|c: char| c.is_alphabetic() && c != 'e' || c == '°')
        .unwrap_or(s.len());
    let Ok(v) = calc::eval(&s[..split]) else {
        return err("start with a number, e.g. 5 km in mi");
    };
    let rest: Vec<&str> = s[split..]
        .split_whitespace()
        .filter(|w| !["in", "to", "as"].contains(w))
        .collect();
    let clean = |w: &str| w.trim_start_matches('°').to_string();
    let Some(from) = rest.first().map(|w| clean(w)) else {
        return err("which unit? e.g. 5 km");
    };
    let to = rest.get(1).map(|w| clean(w));
    let all = units();
    let Some((g, fu)) = all
        .unit
        .iter()
        .find_map(|g| g.units.iter().find(|u| u.id == from).map(|u| (g, u)))
    else {
        return err(format!("unknown unit {from}"));
    };
    let base = to_base(&g.group, fu, v);
    let out: Vec<ToolLine> = g
        .units
        .iter()
        .filter(|u| u.id != fu.id && to.as_ref().is_none_or(|t| *t == u.id))
        .map(|u| {
            line(
                &u.name,
                calc::show((from_base(&g.group, u, base) * 1e6).round() / 1e6),
            )
        })
        .collect();
    if out.is_empty() {
        return err(format!(
            "can't turn {} into {}",
            fu.name,
            to.unwrap_or_default()
        ));
    }
    lines(out)
}

fn iso(ms: i64, offset_min: i64) -> String {
    let l = time::local(ms, offset_min);
    format!(
        "{}-{:02}-{:02} {:02}:{:02}:{:02}",
        l.year, l.month, l.day, l.hour, l.minute, l.second
    )
}

/// Empty = now; a number = Unix seconds (or ms when it is that big); a date "2026-12-03 10:30" = its Unix time.
fn timestamp(input: &str, now_ms: i64, offset_min: i64) -> ToolOutput {
    let ms = if input.is_empty() {
        now_ms
    } else if let Ok(n) = input.parse::<i64>() {
        if n.abs() >= 100_000_000_000 {
            n
        } else {
            n * 1000
        }
    } else {
        let (date, clock) = input.split_once([' ', 'T']).unwrap_or((input, "0:0"));
        let Some(days) = time::parse_date(date) else {
            return err("a Unix time, or a date like 2026-12-03 10:30");
        };
        let mut hms = clock
            .trim_end_matches('Z')
            .split(':')
            .map(|p| p.parse::<i64>().unwrap_or(0));
        let secs =
            hms.next().unwrap_or(0) * 3600 + hms.next().unwrap_or(0) * 60 + hms.next().unwrap_or(0);
        (days * 86_400 + secs - offset_min * 60) * 1000
    };
    lines(vec![
        line("Unix seconds", (ms.div_euclid(1000)).to_string()),
        line("Unix ms", ms.to_string()),
        line("Local", iso(ms, offset_min)),
        line("UTC", format!("{}Z", iso(ms, 0).replace(' ', "T"))),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(t: &str, i: &str) -> String {
        run(t, i, 0, 0, &[7; 64])
            .lines
            .first()
            .map(|l| l.value.clone())
            .unwrap_or_default()
    }

    #[test]
    fn converts() {
        assert_eq!(first("converter", "5 km in mi"), "3.106856");
        assert_eq!(first("converter", "212 °F to c"), "100");
        assert_eq!(first("converter", "1 gib in mb"), "1073.741824");
        assert!(run("converter", "5 parsecs", 0, 0, &[])
            .error
            .contains("unknown unit"));
        assert!(run("converter", "5 km in kg", 0, 0, &[])
            .error
            .contains("can't"));
        assert_eq!(run("converter", "2 h", 0, 0, &[]).lines.len(), 5);
    }

    #[test]
    fn timestamps() {
        let out = run("timestamp", "1700000000", 0, 60, &[]);
        assert_eq!(out.lines[2].value, "2023-11-14 23:13:20");
        assert_eq!(out.lines[3].value, "2023-11-14T22:13:20Z");
        assert_eq!(first("timestamp", "2023-11-14 22:13:20"), "1700000000");
        assert_eq!(first("timestamp", ""), "0");
        assert!(!run("timestamp", "soon", 0, 0, &[]).error.is_empty());
    }

    #[test]
    fn calculates() {
        assert_eq!(first("calculator", "2 * (3 + 4)"), "14");
        assert!(!run("calculator", "2 *", 0, 0, &[]).error.is_empty());
        assert!(run("nope", "", 0, 0, &[]).error.contains("unknown tool"));
    }
}
