//! Integration: provider watches through Core.call: samples arrive while watched, stop when not; modules + menu bar settings.

use std::sync::mpsc;
use std::time::Duration;

use dp_core::Core;
use serde_json::{json, Value};

fn call(c: &Core, m: &str, a: Value) -> Result<Value, dp_core::Error> {
    c.call(m, &a.to_string())
        .map(|s| serde_json::from_str(&s).unwrap())
}

#[cfg(target_os = "linux")]
#[test]
fn watched_providers_emit_until_unwatched() {
    let c = Core::in_memory().unwrap();
    let (tx, rx) = mpsc::channel();
    c.subscribe(move |e| {
        if e.topic.starts_with("provider.") {
            let _ = tx.send((e.topic.clone(), e.payload.clone()));
        }
    });
    call(
        &c,
        "provider.watch",
        json!({ "provider": "memory", "surface": "test", "on": true }),
    )
    .unwrap();
    let (topic, v) = rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(topic, "provider.memory");
    assert!(v["total_bytes"].as_u64().unwrap() > 0);

    // CPU needs two readings: first sample within the prime retry.
    call(
        &c,
        "provider.watch",
        json!({ "provider": "cpu", "surface": "test", "on": true }),
    )
    .unwrap();
    let cpu = loop {
        let (t, v) = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        if t == "provider.cpu" {
            break v;
        }
    };
    assert!(cpu["usage"].as_f64().unwrap() >= 0.0);
    assert!(!cpu["cores"].as_array().unwrap().is_empty());

    // A second watcher gets the cached sample at once.
    call(
        &c,
        "provider.watch",
        json!({ "provider": "memory", "surface": "other", "on": true }),
    )
    .unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_millis(500)).unwrap().0,
        "provider.memory"
    );

    // Going invisible drops the surface's watches; unwatching the rest stops the samples.
    call(
        &c,
        "surface.visible",
        json!({ "surface": "test", "visible": false }),
    )
    .unwrap();
    call(
        &c,
        "provider.watch",
        json!({ "provider": "memory", "surface": "other", "on": false }),
    )
    .unwrap();
    while rx.recv_timeout(Duration::from_millis(100)).is_ok() {} // drain in-flight samples
    assert!(rx.recv_timeout(Duration::from_millis(2500)).is_err());
}

#[test]
fn unknown_provider_is_not_found() {
    let c = Core::in_memory().unwrap();
    let e = call(
        &c,
        "provider.watch",
        json!({ "provider": "warp", "surface": "t", "on": true }),
    );
    assert_eq!(e.unwrap_err().code(), "NotFound");
}

#[test]
fn modules_and_menubar_items_persist() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("core.sqlite");
    {
        let c = Core::open(&db).unwrap();
        let mods = call(&c, "module.list", json!({})).unwrap();
        assert_eq!(mods.as_array().unwrap().len(), 8);
        assert_eq!(
            call(&c, "module.set", json!({ "id": "clipboard", "on": true })).unwrap()["on"],
            true
        );
        assert!(call(&c, "module.set", json!({ "id": "nope", "on": true })).is_err());
        assert_eq!(
            call(&c, "menubar.items", json!({})).unwrap(),
            json!(["overview", "cpu", "memory", "timers"])
        );
        let set = call(
            &c,
            "menubar.set_items",
            json!({ "items": ["cpu", "net_x"] }),
        );
        assert_eq!(set.unwrap_err().code(), "NotFound");
        call(
            &c,
            "menubar.set_items",
            json!({ "items": ["timers", "cpu", "cpu", "disk"] }),
        )
        .unwrap();
    }
    let c = Core::open(&db).unwrap();
    assert_eq!(
        call(&c, "menubar.items", json!({})).unwrap(),
        json!(["timers", "cpu", "disk"])
    );
    let mods = call(&c, "module.list", json!({})).unwrap();
    assert!(mods
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["id"] == "clipboard" && m["on"] == true));
}
