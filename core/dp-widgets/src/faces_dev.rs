//! Developer faces: AI Usage (local logs), Dev Servers (listening ports), Containers (Docker / Podman).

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

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}

fn items<'a>(v: &'a Value, k: &str) -> Vec<&'a Value> {
    v[k].as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

fn empty(need: &str, value: &str, detail: &str) -> Face {
    live(
        need,
        Face {
            kind: "text".into(),
            value: value.into(),
            detail: detail.into(),
            ..Face::default()
        },
    )
}

/// 1_234_567 -> "1.2M".
pub fn tokens(n: f64) -> String {
    match n {
        n if n >= 1e9 => format!("{:.1}B", n / 1e9),
        n if n >= 1e6 => format!("{:.1}M", n / 1e6),
        n if n >= 1e3 => format!("{:.0}k", n / 1e3),
        n => format!("{n:.0}"),
    }
}

fn ai_usage(size: &str, i: &Inputs) -> Face {
    let Some(v) = i.sample("ai_usage") else {
        return empty("ai_usage", "…", "");
    };
    let tools = items(v, "tools");
    let Some(first) = tools.first() else {
        return empty(
            "ai_usage",
            "No AI tools",
            "Claude Code and Codex logs are read",
        );
    };
    live(
        "ai_usage",
        Face {
            kind: "list".into(),
            value: tokens(f(first, "today_tokens")),
            detail: format!("{} today", s(first, "name")),
            lines: tools
                .iter()
                .take(rows(size))
                .map(|t| {
                    format!(
                        "{}: {} today, {} in 5 h",
                        s(t, "name"),
                        tokens(f(t, "today_tokens")),
                        tokens(f(t, "window_tokens"))
                    )
                })
                .collect(),
            ..Face::default()
        },
    )
}

fn dev_servers(size: &str, i: &Inputs) -> Face {
    let Some(v) = i.sample("devservers") else {
        return empty("devservers", "…", "");
    };
    let list = items(v, "servers");
    if list.is_empty() {
        return empty("devservers", "No servers", "Your listening ports show here");
    }
    live(
        "devservers",
        Face {
            kind: "list".into(),
            value: format!("{} running", list.len()),
            detail: "Dev servers".into(),
            lines: list
                .iter()
                .take(rows(size))
                .map(|x| format!(":{}  {}", f(x, "port"), s(x, "process")))
                .collect(),
            ..Face::default()
        },
    )
}

fn containers(size: &str, i: &Inputs) -> Face {
    let Some(v) = i.sample("docker") else {
        return empty("docker", "…", "");
    };
    if v["available"] != true {
        return empty("docker", "No Docker", "Docker or Podman socket not found");
    }
    let list = items(v, "containers");
    let running = list.iter().filter(|c| c["state"] == "running").count();
    live(
        "docker",
        Face {
            kind: "list".into(),
            value: format!("{running} of {} running", list.len()),
            detail: "Containers".into(),
            lines: list
                .iter()
                .take(rows(size))
                .map(|c| {
                    format!(
                        "{} {}  {}",
                        if c["state"] == "running" {
                            "●"
                        } else {
                            "○"
                        },
                        s(c, "name"),
                        s(c, "status")
                    )
                })
                .collect(),
            ..Face::default()
        },
    )
}

pub(crate) fn face(widget: &str, size: &str, _o: &Options, i: &Inputs) -> Option<Face> {
    Some(match widget {
        "ai_usage" => ai_usage(size, i),
        "dev_servers" => dev_servers(size, i),
        "containers" => containers(size, i),
        _ => return None,
    })
}
