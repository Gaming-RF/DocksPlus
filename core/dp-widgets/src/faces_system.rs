//! System faces: activity, battery, network, storage, machine health, top apps, disk activity (live provider data).

use serde_json::Value;

use crate::{bytes, pct, rate, rows, Face, Inputs, Options};

pub(crate) fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

fn live(needs: &[&str], face: Face) -> Face {
    Face {
        live: true,
        needs: needs.iter().map(|s| s.to_string()).collect(),
        ..face
    }
}

/// Waiting for a first sample.
fn waiting(needs: &[&str]) -> Face {
    live(
        needs,
        Face {
            kind: "figure".into(),
            value: "…".into(),
            ..Face::default()
        },
    )
}

fn activity(size: &str, i: &Inputs) -> Face {
    let Some(c) = i.sample("cpu") else {
        return waiting(&["cpu", "memory"]);
    };
    let mut lines = vec![format!("Load {:.2}", f(c, "load1"))];
    if let Some(m) = i.sample("memory") {
        lines.push(format!(
            "Memory {} of {}",
            bytes(f(m, "used_bytes")),
            bytes(f(m, "total_bytes"))
        ));
    }
    let cores: Vec<f64> = c["cores"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| x.as_f64().unwrap_or(0.0) / 100.0)
                .collect()
        })
        .unwrap_or_default();
    live(
        &["cpu", "memory"],
        Face {
            kind: if size == "S" {
                "ring".into()
            } else {
                "bars".into()
            },
            value: pct(f(c, "usage")),
            detail: "CPU".into(),
            progress: Some(f(c, "usage") / 100.0),
            bars: if size == "S" { vec![] } else { cores },
            lines,
            ..Face::default()
        },
    )
}

fn battery(size: &str, i: &Inputs) -> Face {
    let Some(b) = i.sample("battery") else {
        return waiting(&["battery"]);
    };
    if b["present"] != true {
        return live(
            &["battery"],
            Face {
                kind: "figure".into(),
                value: "On power".into(),
                detail: "No battery".into(),
                ..Face::default()
            },
        );
    }
    let mins = |k: &str| {
        b[k].as_u64()
            .map(|s| format!("{}:{:02}", s / 3600, s / 60 % 60))
    };
    let detail = match b["state"].as_str() {
        Some("charging") => mins("time_to_full_s")
            .map(|t| format!("Full in {t}"))
            .unwrap_or("Charging".into()),
        Some("full") => "Full".into(),
        _ => mins("time_to_empty_s")
            .map(|t| format!("{t} left"))
            .unwrap_or_default(),
    };
    live(
        &["battery"],
        Face {
            kind: "ring".into(),
            value: pct(f(b, "percent")),
            detail,
            progress: Some(f(b, "percent") / 100.0),
            lines: if size == "S" {
                vec![]
            } else {
                vec![if b["on_ac"] == true {
                    "Power adapter".into()
                } else {
                    "Battery".into()
                }]
            },
            ..Face::default()
        },
    )
}

fn network(i: &Inputs) -> Face {
    let Some(n) = i.sample("net") else {
        return waiting(&["net"]);
    };
    live(
        &["net"],
        Face {
            kind: "figure".into(),
            value: rate(f(n, "rx_bps")),
            detail: format!("down · up {}", rate(f(n, "tx_bps"))),
            ..Face::default()
        },
    )
}

fn volumes(d: &Value) -> Vec<&Value> {
    d["volumes"]
        .as_array()
        .map(|v| v.iter().collect())
        .unwrap_or_default()
}

fn storage(size: &str, i: &Inputs) -> Face {
    let Some(d) = i.sample("disk") else {
        return waiting(&["disk"]);
    };
    let vols: Vec<&Value> = volumes(d).into_iter().take(rows(size)).collect();
    let used = |v: &Value| 1.0 - f(v, "free_bytes") / f(v, "total_bytes").max(1.0);
    let first = vols.first().copied();
    live(
        &["disk"],
        Face {
            kind: "bars".into(),
            value: first
                .map(|v| format!("{} free", bytes(f(v, "free_bytes"))))
                .unwrap_or_default(),
            bars: vols.iter().map(|v| used(v)).collect(),
            lines: vols
                .iter()
                .map(|v| {
                    format!(
                        "{} {}",
                        v["mount"].as_str().unwrap_or(""),
                        pct(used(v) * 100.0)
                    )
                })
                .collect(),
            ..Face::default()
        },
    )
}

fn disk_activity(i: &Inputs) -> Face {
    let Some(d) = i.sample("disk") else {
        return waiting(&["disk"]);
    };
    live(
        &["disk"],
        Face {
            kind: "figure".into(),
            value: rate(f(d, "read_bps")),
            detail: format!("read · write {}", rate(f(d, "write_bps"))),
            ..Face::default()
        },
    )
}

fn top_apps(size: &str, i: &Inputs) -> Face {
    let Some(p) = i.sample("processes") else {
        return waiting(&["processes"]);
    };
    let lines = p["top_cpu"]
        .as_array()
        .map(|a| {
            a.iter()
                .take(rows(size))
                .map(|x| format!("{} {:.0}%", x["name"].as_str().unwrap_or("?"), f(x, "cpu")))
                .collect()
        })
        .unwrap_or_default();
    live(
        &["processes"],
        Face {
            kind: "list".into(),
            lines,
            ..Face::default()
        },
    )
}

/// Plain-words health: memory pressure, load per core, fullest disk.
fn machine_health(i: &Inputs) -> Face {
    let needs = ["cpu", "memory", "disk"];
    let (Some(c), Some(m)) = (i.sample("cpu"), i.sample("memory")) else {
        return waiting(&needs);
    };
    let cores = c["cores"].as_array().map_or(1, |a| a.len().max(1)) as f64;
    let mut issues = vec![];
    if f(c, "load1") / cores > 1.0 {
        issues.push("CPU is overloaded".to_string());
    }
    if m["pressure"].as_f64().unwrap_or(0.0) > 10.0
        || f(m, "available_bytes") / f(m, "total_bytes").max(1.0) < 0.1
    {
        issues.push("Memory is tight".to_string());
    }
    if let Some(d) = i.sample("disk") {
        for v in volumes(d) {
            if f(v, "free_bytes") / f(v, "total_bytes").max(1.0) < 0.1 {
                issues.push(format!(
                    "{} is almost full",
                    v["mount"].as_str().unwrap_or("A disk")
                ));
            }
        }
    }
    let ok = issues.is_empty();
    live(
        &needs,
        Face {
            kind: "list".into(),
            value: if ok {
                "All good".into()
            } else {
                format!("{} to look at", issues.len())
            },
            lines: issues,
            progress: Some(if ok { 1.0 } else { 0.5 }),
            ..Face::default()
        },
    )
}

pub(crate) fn face(widget: &str, size: &str, _o: &Options, i: &Inputs) -> Option<Face> {
    Some(match widget {
        "activity" => activity(size, i),
        "battery" => battery(size, i),
        "network" => network(i),
        "storage" => storage(size, i),
        "disk_activity" => disk_activity(i),
        "top_apps" => top_apps(size, i),
        "machine_health" => machine_health(i),
        _ => return None,
    })
}
