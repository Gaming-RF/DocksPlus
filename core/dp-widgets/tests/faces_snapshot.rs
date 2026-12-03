//! Phase 6 gate: every desktop widget × size × appearance has a face, matching tests/snapshots/faces.jsonl.
//! Rewrite the snapshot after an intended change: `UPDATE_SNAPSHOTS=1 cargo test -p dp-widgets`.

use std::collections::BTreeMap;

use dp_widgets::{desk, face, palette, rows, Face, Inputs, APPEARANCES};
use serde_json::json;

/// Wednesday 2 December 2026, 13:30 local (UTC+1), with sample data for every provider.
fn inputs() -> Inputs {
    let now = 1_796_214_600_000;
    let mut samples = BTreeMap::new();
    samples.insert(
        "cpu".into(),
        json!({"usage": 23.5, "cores": [10.0, 40.0, 20.0, 24.0], "load1": 0.82}),
    );
    samples.insert(
        "memory".into(),
        json!({"total_bytes": 16e9, "used_bytes": 9.5e9, "available_bytes": 6.5e9,
        "swap_total_bytes": 2e9, "swap_used_bytes": 0, "pressure": 0.4}),
    );
    samples.insert(
        "disk".into(),
        json!({"volumes": [
        {"mount": "/", "device": "nvme0n1p2", "total_bytes": 512e9, "free_bytes": 200e9},
        {"mount": "/home", "device": "sda1", "total_bytes": 2e12, "free_bytes": 0.1e12}],
        "read_bps": 1.2e6, "write_bps": 300e3}),
    );
    samples.insert(
        "net".into(),
        json!({"rx_bps": 2.5e6, "tx_bps": 120e3, "interfaces": []}),
    );
    samples.insert(
        "battery".into(),
        json!({"present": true, "percent": 76.0, "state": "discharging", "on_ac": false,
        "time_to_empty_s": 11_400, "time_to_full_s": null}),
    );
    samples.insert(
        "processes".into(),
        json!({"top_cpu": [
        {"pid": 1, "name": "firefox", "cpu": 31.0, "memory_bytes": 1e9},
        {"pid": 2, "name": "gnome-shell", "cpu": 7.5, "memory_bytes": 4e8},
        {"pid": 3, "name": "code", "cpu": 3.0, "memory_bytes": 9e8},
        {"pid": 4, "name": "spotify", "cpu": 1.0, "memory_bytes": 3e8}], "top_memory": []}),
    );
    samples.insert(
        "devices".into(),
        json!({"devices": [{"name": "MX Master", "kind": "mouse", "percent": 64.0, "charging": false},
        {"name": "Buds", "kind": "headset", "percent": 20.0, "charging": true}]}),
    );
    samples.insert(
        "sensors".into(),
        json!({"temps": [{"label": "CPU", "celsius": 61.5}, {"label": "SSD", "celsius": 44.0}],
        "fans": [{"label": "Fan 1", "rpm": 1450}]}),
    );
    samples.insert(
        "wifi".into(),
        json!({"connected": true, "ssid": "Home", "iface": "wlan0", "signal_percent": 72.0, "rate_mbps": 866.7}),
    );
    samples.insert(
        "backups".into(),
        json!({"tool": "deja_dup", "last_ms": now - 26 * 3_600_000}),
    );
    samples.insert(
        "ai_usage".into(),
        json!({"tools": [{"id": "claude_code", "name": "Claude Code", "today_tokens": 1_250_000, "today_messages": 120,
        "window_tokens": 400_000, "last_used_ms": now - 60_000, "model": "claude-x"}]}),
    );
    samples.insert(
        "devservers".into(),
        json!({"servers": [{"port": 3000, "process": "node", "pid": 10, "url": "http://localhost:3000"}]}),
    );
    samples.insert(
        "docker".into(),
        json!({"available": true, "containers": [{"name": "db", "image": "postgres", "state": "running", "status": "Up 2 hours"},
        {"name": "old", "image": "redis", "state": "exited", "status": "Exited (0) 3 days ago"}]}),
    );
    Inputs {
        now_ms: now,
        offset_min: 60,
        samples,
        timers: vec![
            json!({"id": "t1", "label": "Tea", "duration_ms": 300_000, "state": "running",
            "ends_at_ms": now + 125_000, "remaining_ms": 125_000}),
        ],
        notes: vec![json!({"id": "n1", "body": "Groceries\nmilk\neggs\n\nbread"})],
        media: Some(
            json!({"title": "Night Drive", "artist": "The Examples", "length_ms": 200_000, "position_ms": 50_000,
            "position_at_ms": now - 10_000, "playing": true, "art_path": "/tmp/art.png"}),
        ),
        photos: vec!["/pics/a.jpg".into(), "/pics/b.jpg".into()],
        calendar: vec![
            json!({"id": "a", "title": "Standup", "start_ms": now + 20 * 60_000, "end_ms": now + 35 * 60_000, "all_day": false, "url": null}),
            json!({"id": "b", "title": "Design review", "start_ms": now + 3 * 3_600_000, "end_ms": now + 4 * 3_600_000, "all_day": false, "url": null}),
            json!({"id": "c", "title": "Sam's birthday", "start_ms": now + 86_400_000, "end_ms": now + 2 * 86_400_000, "all_day": true, "url": null}),
        ],
        lyrics: Some(
            json!({"track": "The Examples — Night Drive", "state": "found", "synced": true, "lines": [
            {"at_ms": 0, "text": "Engine hums"}, {"at_ms": 55_000, "text": "City lights"}, {"at_ms": 70_000, "text": "Night drive"}]}),
        ),
        // 2 December 2024 and 2025 (local): On This Day shows the newest.
        photo_dates: vec![
            ("/pics/2024.jpg".into(), now - 2 * 365 * 86_400_000),
            ("/pics/2025.jpg".into(), now - 365 * 86_400_000),
            ("/pics/other.jpg".into(), now - 40 * 86_400_000),
        ],
        // Today: Code 2 h, a 20 min break, Firefox 40 min up to now; yesterday Code 3 h.
        usage: vec![
            used(
                "code",
                "Code",
                "dev",
                now - 86_400_000 - 3 * H,
                now - 86_400_000,
            ),
            used("code", "Code", "dev", now - 3 * H, now - H),
            used("firefox", "Firefox", "web", now - 40 * M, now),
        ],
        instance: "w1".into(),
        jobs: dev_jobs(),
        stopwatch: Some(
            json!({"state": "running", "started_at_ms": now - 20_000, "elapsed_ms": 63_000, "laps": [30_000, 70_000]}),
        ),
        todos: vec![
            json!({"id": "d1", "text": "Buy milk", "done": false, "created_at_ms": 1, "done_at_ms": null}),
            json!({"id": "d2", "text": "Call Sam", "done": true, "created_at_ms": 2, "done_at_ms": 3}),
        ],
    }
}

const KINDS: &[&str] = &[
    "clock",
    "figure",
    "ring",
    "bars",
    "list",
    "grid",
    "image",
    "text",
    "unavailable",
];

fn options(widget: &str) -> Vec<(String, String)> {
    let o = |k: &str, v: &str| vec![(k.to_string(), v.to_string())];
    match widget {
        "countdown" => o("date", "2026-12-25"),
        "daylight" => o("place", "51.5,-0.13"),
        "photo_frame" => o("folder", "/pics"),
        "git" => o("path", "/src/app"),
        "endpoints" => o("urls", "https://example.com, http://localhost:3000/health"),
        "gh_actions" => o("repo", "acme/app"),
        "commands" => o("commands", "make test\nuptime"),
        _ => vec![],
    }
}

/// sRGB relative luminance of "#rrggbb" or "rgba(r,g,b,a)" laid over a backdrop luminance.
fn lum(c: &str, backdrop: f64) -> f64 {
    let (rgb, a): ([f64; 3], f64) = if let Some(h) = c.strip_prefix('#') {
        let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64 / 255.0;
        ([v(0), v(2), v(4)], 1.0)
    } else {
        let n: Vec<f64> = c
            .trim_start_matches("rgba(")
            .trim_end_matches(')')
            .split(',')
            .map(|x| x.trim().parse().unwrap())
            .collect();
        ([n[0] / 255.0, n[1] / 255.0, n[2] / 255.0], n[3])
    };
    let lin = |v: f64| {
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
    l * a + backdrop * (1.0 - a)
}

fn contrast(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// JSON with keys sorted at every level, whatever serde_json features the workspace turns on.
fn canonical(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Object(m) => {
            let sorted: BTreeMap<&String, String> =
                m.iter().map(|(k, v)| (k, canonical(v))).collect();
            let body: Vec<String> = sorted
                .iter()
                .map(|(k, v)| format!("{}:{v}", serde_json::to_string(k).unwrap()))
                .collect();
            format!("{{{}}}", body.join(","))
        }
        serde_json::Value::Array(a) => format!(
            "[{}]",
            a.iter().map(canonical).collect::<Vec<_>>().join(",")
        ),
        other => other.to_string(),
    }
}

#[test]
fn every_widget_size_and_appearance() {
    let i = inputs();
    let mut ids: Vec<&str> = desk("linux")
        .iter()
        .chain(desk("mac").iter())
        .map(|d| d.id.as_str())
        .collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 56, "catalog says 56 desk widgets");
    let mut lines = vec![];
    let mut defs = desk("mac");
    defs.extend(desk("linux").into_iter().filter(|d| !d.os.is_empty()));
    for d in defs {
        let o = options(&d.id);
        for size in &d.sizes {
            let mut base: Option<Face> = None;
            for app in APPEARANCES {
                let f = face(&d.id, size, app, &o, &i)
                    .unwrap_or_else(|| panic!("{} has no face", d.id));
                assert!(KINDS.contains(&f.kind.as_str()), "{} kind {}", d.id, f.kind);
                assert!(!f.title.is_empty(), "{} {size} title", d.id);
                assert!(
                    f.lines.len() <= rows(size),
                    "{} {size}: {} lines",
                    d.id,
                    f.lines.len()
                );
                assert!(
                    f.progress.is_none_or(|p| (0.0..=1.0).contains(&p)),
                    "{} progress",
                    d.id
                );
                assert!(
                    f.bars.iter().all(|b| (0.0..=1.0).contains(b)),
                    "{} bars",
                    d.id
                );
                assert_eq!(f.palette.as_ref(), Some(&palette(app)));
                let mut bare = f.clone();
                bare.palette = None;
                match &base {
                    None => base = Some(bare),
                    Some(b) => assert_eq!(
                        &bare, b,
                        "{} {size}: only the palette may change with {app}",
                        d.id
                    ),
                }
            }
            let mut v = serde_json::to_value(base.unwrap()).unwrap();
            v.as_object_mut().unwrap().remove("palette");
            lines.push(canonical(&v));
        }
    }
    let body = lines.join("\n") + "\n";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots/faces.jsonl");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(path, &body).unwrap();
    }
    let want = std::fs::read_to_string(path).unwrap_or_default();
    for (n, (got, want)) in body.lines().zip(want.lines()).enumerate() {
        assert_eq!(
            got,
            want,
            "snapshot line {} differs (UPDATE_SNAPSHOTS=1 to accept)",
            n + 1
        );
    }
    assert_eq!(
        body.lines().count(),
        want.lines().count(),
        "snapshot length (UPDATE_SNAPSHOTS=1 to accept)"
    );
}

#[test]
fn palettes_are_readable() {
    // Opaque appearances: text vs card. Clear / Tinted: over a mid-grey wallpaper (they blur it).
    for app in APPEARANCES {
        let p = palette(app);
        let backdrop = 0.2;
        let bg = lum(&p.bg, backdrop);
        assert!(contrast(lum(&p.fg, bg), bg) >= 4.5, "{app} fg");
        assert!(contrast(lum(&p.dim, bg), bg) >= 3.0, "{app} dim");
    }
}

#[test]
fn unknown_widgets_have_no_face() {
    assert!(face("nope", "S", "dark", &[], &inputs()).is_none());
}

const M: i64 = 60_000;
const H: i64 = 3_600_000;

fn used(
    app: &str,
    name: &str,
    category: &str,
    start_ms: i64,
    end_ms: i64,
) -> dp_widgets::screen::Use {
    dp_widgets::screen::Use {
        app_id: app.into(),
        name: name.into(),
        category: category.into(),
        start_ms,
        end_ms,
    }
}

/// Job results as the platform runner reports them.
fn dev_jobs() -> BTreeMap<String, serde_json::Value> {
    let now = 1_796_214_600_000_i64;
    let days: Vec<serde_json::Value> = (0..7)
        .map(|d| json!({"contributionCount": d % 4 * 2, "date": "x"}))
        .collect();
    let weeks: Vec<serde_json::Value> =
        (0..53).map(|_| json!({"contributionDays": days})).collect();
    [
        ("git:/src/app", json!({"name": "app", "branch": "main", "ahead": 1, "behind": 0, "changed": 3, "untracked": 1, "conflicts": 0, "subject": "Fix login", "last_ms": now - 7_200_000})),
        ("http:https://example.com", json!({"ok": true, "status": 200, "ms": 120})),
        ("http:http://localhost:3000/health", json!({"ok": false, "status": 0, "ms": 3, "error": "connection refused"})),
        ("gh:notifications?per_page=20", json!([{"subject": {"title": "Release v2"}}, {"subject": {"title": "Bug: crash on start"}}])),
        ("gh:search/issues?q=is:open+is:pr+author:@me&per_page=10", json!({"total_count": 2, "items": []})),
        ("gh:search/issues?q=is:open+is:pr+review-requested:@me&per_page=10", json!({"total_count": 1, "items": [{"repository_url": "https://api.github.com/repos/acme/app", "number": 42, "title": "Add cache"}]})),
        ("gh:repos/acme/app/actions/runs?per_page=6", json!({"workflow_runs": [{"name": "CI", "head_branch": "main", "status": "completed", "conclusion": "failure"}, {"name": "CI", "head_branch": "dev", "status": "in_progress", "conclusion": null}]})),
        ("gh_contrib:", json!({"data": {"viewer": {"contributionsCollection": {"contributionCalendar": {"totalContributions": 1234, "weeks": weeks}}}}})),
        ("shell:make test", json!({"code": 0, "out": "ok", "ms": 900, "at_ms": now - 300_000})),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

/// Every option key a face reads is in catalog/widget-options.toml (so the Settings app can show it).
#[test]
fn option_keys_are_in_the_catalog() {
    let known: std::collections::BTreeSet<String> = desk("linux")
        .into_iter()
        .chain(desk("mac"))
        .flat_map(|d| d.options.iter().map(|o| o.key.clone()))
        .chain(["label".to_string()])
        .collect();
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    for f in std::fs::read_dir(src).unwrap().flatten() {
        let text = std::fs::read_to_string(f.path()).unwrap();
        for pat in ["opt(o, \"", "list(o, \""] {
            for part in text.split(pat).skip(1) {
                let key = part.split('"').next().unwrap();
                assert!(
                    known.contains(key),
                    "{}: option {key} is not in widget-options.toml",
                    f.path().display()
                );
            }
        }
    }
    assert!(desk("linux")
        .iter()
        .any(|d| d.id == "git" && d.options[0].kind == "lines"));
}
