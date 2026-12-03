//! Hardware faces: Devices (accessory batteries), Temperature and Fans, Wi-Fi Signal, Backups.

use serde_json::Value;

use crate::faces_system::f;
use crate::{rows, Face, Inputs, Options};

fn live(need: &str, face: Face) -> Face {
    Face {
        live: true,
        needs: vec![need.into()],
        ..face
    }
}

fn waiting(need: &str) -> Face {
    live(
        need,
        Face {
            kind: "figure".into(),
            value: "…".into(),
            ..Face::default()
        },
    )
}

fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    v[k].as_array().into_iter().flatten()
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}

fn devices(size: &str, i: &Inputs) -> Face {
    let Some(d) = i.sample("devices") else {
        return waiting("devices");
    };
    let all: Vec<&Value> = list(d, "devices").collect();
    let Some(first) = all.first() else {
        return live(
            "devices",
            Face {
                kind: "text".into(),
                value: "No devices".into(),
                detail: "Accessories with a battery show here".into(),
                ..Face::default()
            },
        );
    };
    live(
        "devices",
        Face {
            kind: if size == "S" {
                "ring".into()
            } else {
                "bars".into()
            },
            value: format!("{:.0}%", f(first, "percent")),
            detail: s(first, "name").into(),
            progress: Some(f(first, "percent") / 100.0),
            bars: all
                .iter()
                .take(rows(size))
                .map(|x| f(x, "percent") / 100.0)
                .collect(),
            lines: all
                .iter()
                .take(rows(size))
                .map(|x| {
                    format!(
                        "{} {:.0}%{}",
                        s(x, "name"),
                        f(x, "percent"),
                        if x["charging"] == true { " ⚡" } else { "" }
                    )
                })
                .collect(),
            ..Face::default()
        },
    )
}

fn temp_fans(size: &str, i: &Inputs) -> Face {
    let Some(v) = i.sample("sensors") else {
        return waiting("sensors");
    };
    let temps: Vec<&Value> = list(v, "temps").collect();
    let Some(hot) = temps.first() else {
        return live(
            "sensors",
            Face {
                kind: "text".into(),
                value: "No sensors".into(),
                ..Face::default()
            },
        );
    };
    let mut lines: Vec<String> = temps
        .iter()
        .skip(1)
        .map(|t| format!("{} {:.0}°", s(t, "label"), f(t, "celsius")))
        .collect();
    lines.extend(list(v, "fans").map(|x| format!("{} {} rpm", s(x, "label"), f(x, "rpm"))));
    lines.truncate(rows(size));
    live(
        "sensors",
        Face {
            kind: "ring".into(),
            value: format!("{:.0}°", f(hot, "celsius")),
            detail: s(hot, "label").into(),
            progress: Some((f(hot, "celsius") / 100.0).clamp(0.0, 1.0)),
            lines,
            ..Face::default()
        },
    )
}

fn wifi(i: &Inputs) -> Face {
    let Some(w) = i.sample("wifi") else {
        return waiting("wifi");
    };
    if w["connected"] != true {
        return live(
            "wifi",
            Face {
                kind: "text".into(),
                value: "Not connected".into(),
                detail: "Wi-Fi".into(),
                ..Face::default()
            },
        );
    }
    let signal = w["signal_percent"].as_f64();
    let mut detail = signal.map(|p| format!("{p:.0}%")).unwrap_or_default();
    if let Some(r) = w["rate_mbps"].as_f64() {
        detail = [detail, format!("{r:.0} Mb/s")]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
    }
    live(
        "wifi",
        Face {
            kind: "ring".into(),
            value: if s(w, "ssid").is_empty() {
                "Wi-Fi".into()
            } else {
                s(w, "ssid").into()
            },
            detail,
            progress: signal.map(|p| p / 100.0),
            ..Face::default()
        },
    )
}

/// "3 h ago", "2 days ago".
pub(crate) fn ago(ms: i64, now: i64) -> String {
    let m = (now - ms).max(0) / 60_000;
    match m {
        0 => "just now".into(),
        m if m < 60 => format!("{m} min ago"),
        m if m < 48 * 60 => format!("{} h ago", m / 60),
        m => format!("{} days ago", m / 1440),
    }
}

fn backups(i: &Inputs) -> Face {
    let Some(b) = i.sample("backups") else {
        return waiting("backups");
    };
    let tool = match s(b, "tool") {
        "deja_dup" => "Deja Dup",
        "timeshift" => "Timeshift",
        _ => "",
    };
    let face = match b["last_ms"].as_i64() {
        Some(t) => Face {
            kind: "figure".into(),
            value: ago(t, i.now_ms),
            detail: format!("Last backup · {tool}"),
            ..Face::default()
        },
        None => Face {
            kind: "text".into(),
            value: "No backups".into(),
            detail: "Deja Dup or Timeshift backups show here".into(),
            ..Face::default()
        },
    };
    Face {
        needs: vec!["backups".into()],
        ..face
    }
}

pub(crate) fn face(widget: &str, size: &str, _o: &Options, i: &Inputs) -> Option<Face> {
    Some(match widget {
        "devices" => devices(size, i),
        "temp_fans" => temp_fans(size, i),
        "wifi" => wifi(i),
        "backups" => backups(i),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn ago() {
        assert_eq!(super::ago(0, 30_000), "just now");
        assert_eq!(super::ago(0, 3 * 3_600_000), "3 h ago");
        assert_eq!(super::ago(0, 72 * 3_600_000), "3 days ago");
    }
}
