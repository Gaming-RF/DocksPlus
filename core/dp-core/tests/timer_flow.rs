//! Integration: timers through Core.call, events, scheduler finishing, ring owner, persistence.

use std::sync::mpsc;
use std::time::Duration;

use dp_core::Core;
use serde_json::Value;

fn call(c: &Core, m: &str, a: &str) -> Value {
    serde_json::from_str(&c.call(m, a).unwrap()).unwrap()
}

#[test]
fn start_pause_resume_cancel() {
    let c = Core::in_memory().unwrap();
    let t = call(
        &c,
        "timer.start",
        r#"{"label":"Tea","duration_ms":60000,"surface":"cli"}"#,
    );
    let id = t["id"].as_str().unwrap().to_string();
    assert_eq!(t["state"], "running");
    let p = call(&c, "timer.pause", &format!(r#"{{"id":"{id}"}}"#));
    assert_eq!(p["state"], "paused");
    assert!(p["ends_at_ms"].is_null());
    assert!(c
        .call("timer.pause", &format!(r#"{{"id":"{id}"}}"#))
        .is_err());
    assert_eq!(
        call(&c, "timer.resume", &format!(r#"{{"id":"{id}"}}"#))["state"],
        "running"
    );
    assert!(c
        .call("timer.dismiss", &format!(r#"{{"id":"{id}"}}"#))
        .is_err());
    call(&c, "timer.cancel", &format!(r#"{{"id":"{id}"}}"#));
    assert_eq!(call(&c, "timer.list", ""), Value::Array(vec![]));
}

#[test]
fn bad_input_is_rejected() {
    let c = Core::in_memory().unwrap();
    assert_eq!(c.call("nope", "{}").unwrap_err().code(), "UnknownMethod");
    assert_eq!(c.call("timer.start", "{}").unwrap_err().code(), "BadArgs");
    let zero = r#"{"label":"x","duration_ms":0,"surface":"cli"}"#;
    assert_eq!(c.call("timer.start", zero).unwrap_err().code(), "BadArgs");
    assert_eq!(
        c.call("timer.cancel", r#"{"id":"missing"}"#)
            .unwrap_err()
            .code(),
        "NotFound"
    );
}

#[test]
fn scheduler_finishes_once_with_visible_ring_owner() {
    let c = Core::in_memory().unwrap();
    let (tx, rx) = mpsc::channel();
    c.subscribe(move |e| {
        if e.topic == "timer.finished" {
            tx.send(e.payload.clone()).unwrap();
        }
    });
    call(
        &c,
        "surface.visible",
        r#"{"surface":"menubar","visible":true}"#,
    );
    call(
        &c,
        "timer.start",
        r#"{"label":"quick","duration_ms":60,"surface":"cli"}"#,
    );
    let done = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("timer.finished");
    assert_eq!(done["state"], "finished");
    assert_eq!(done["ring_owner"], "menubar");
    assert!(
        rx.recv_timeout(Duration::from_millis(200)).is_err(),
        "rang twice"
    );
}

#[test]
fn timers_persist_and_overdue_ones_finish_on_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("core.sqlite");
    {
        let c = Core::open(&path).unwrap();
        call(
            &c,
            "timer.start",
            r#"{"label":"long","duration_ms":3600000,"surface":"cli"}"#,
        );
        call(
            &c,
            "timer.start",
            r#"{"label":"short","duration_ms":30,"surface":"cli"}"#,
        );
    }
    std::thread::sleep(Duration::from_millis(80));
    let c = Core::open(&path).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let list = call(&c, "timer.list", "");
    let states: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["running", "finished"]);
}

#[test]
fn drop_never_hangs() {
    // Regression: stop flag was set outside the lock, so a notify could be lost and Drop's join hung.
    for _ in 0..500 {
        drop(Core::in_memory().unwrap());
    }
}
