//! Integration: clipboard capture through Core.call: skips, kinds, dedupe, search, pins, clear, pause, images, transforms.

use std::sync::{Arc, Mutex};

use base64::Engine;
use dp_core::settings::Settings;
use dp_core::Core;
use serde_json::{json, Value};

fn core() -> Core {
    let mut s = Settings::default();
    s.modules.insert("clipboard".into(), true);
    Core::in_memory_with(s).unwrap()
}

fn call(c: &Core, m: &str, a: Value) -> Value {
    serde_json::from_str(&c.call(m, &a.to_string()).unwrap()).unwrap()
}

fn add(c: &Core, text: &str, app: &str) -> Value {
    call(
        c,
        "clipboard.add",
        json!({ "text": text, "files": [], "image_png_b64": null, "types": ["text/plain"], "source_app": app }),
    )
}

fn list(c: &Core, query: &str, filter: &str) -> Vec<Value> {
    call(
        c,
        "clipboard.list",
        json!({ "query": query, "filter": filter, "limit": 0 }),
    )
    .as_array()
    .unwrap()
    .clone()
}

#[test]
fn off_module_and_password_managers_store_nothing() {
    let off = Core::in_memory().unwrap(); // clipboard is off by default
    assert!(add(&off, "hello", "org.gnome.TextEditor").is_null());

    let c = core();
    for app in [
        "org.keepassxc.KeePassXC",
        "1password",
        "com.bitwarden.desktop",
        "Bitwarden",
    ] {
        assert!(
            add(&c, "correct horse battery staple", app).is_null(),
            "{app}"
        );
    }
    let hinted = json!({ "text": "s3cret", "files": [], "image_png_b64": null,
        "types": ["text/plain", "x-kde-passwordManagerHint"], "source_app": "firefox" });
    assert!(call(&c, "clipboard.add", hinted).is_null());
    assert!(list(&c, "", "all").is_empty());
}

#[test]
fn kinds_dedupe_and_order() {
    let c = core();
    let events = Arc::new(Mutex::new(vec![]));
    let e = events.clone();
    c.subscribe(move |ev| e.lock().unwrap().push(ev.topic.clone()));

    assert_eq!(
        add(&c, "https://example.com/?utm_source=x", "firefox")["kind"],
        "link"
    );
    assert_eq!(add(&c, "#ff8800", "inkscape")["kind"], "colour");
    let first = add(&c, "Invoice 42 for March", "org.gnome.TextEditor");
    assert_eq!(first["kind"], "text");
    assert_eq!(list(&c, "", "all").len(), 3);

    std::thread::sleep(std::time::Duration::from_millis(2));
    add(&c, "https://example.com/?utm_source=x", "firefox"); // duplicate jumps to top
    let all = list(&c, "", "all");
    assert_eq!(all.len(), 3);
    assert_eq!(all[0]["kind"], "link");
    assert_eq!(list(&c, "", "colour").len(), 1);
    assert_eq!(
        events
            .lock()
            .unwrap()
            .iter()
            .filter(|t| *t == "clipboard.added")
            .count(),
        4
    );

    let hits = list(&c, "invoce march", "all"); // typo-tolerant
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["id"], first["id"]);
    assert_eq!(list(&c, "today", "all").len(), 3);
    assert!(list(&c, "yesterday", "all").is_empty());
}

#[test]
fn secrets_are_flagged_with_expiry() {
    let c = core();
    let otp = add(&c, "482913", "org.gnome.Fractal");
    assert_eq!(otp["secret"], "otp");
    let ttl = otp["expires_at_ms"].as_i64().unwrap() - otp["copied_at_ms"].as_i64().unwrap();
    assert_eq!(ttl, 10 * 60 * 1000);
    assert!(add(&c, "plain words", "x")["secret"].is_null());
}

#[test]
fn pins_survive_clear_and_boards_unpin_on_delete() {
    let c = core();
    let a = add(&c, "keep me", "x");
    add(&c, "drop me", "x");
    let id = a["id"].as_str().unwrap();
    assert_eq!(
        call(
            &c,
            "clipboard.pin",
            json!({ "id": id, "pinboard": "pinned" })
        )["pinboard"],
        "pinned"
    );
    assert_eq!(list(&c, "", "pinned").len(), 1);
    assert_eq!(
        call(&c, "clipboard.clear", json!({ "range": "all" })),
        json!(1)
    );
    assert_eq!(list(&c, "", "all").len(), 1);

    let b = call(
        &c,
        "pinboard.create",
        json!({ "name": "Snippets", "colour": "#3a7bf2", "symbol": "pin" }),
    );
    let bid = b["id"].as_str().unwrap();
    call(&c, "clipboard.pin", json!({ "id": id, "pinboard": bid }));
    call(&c, "pinboard.delete", json!({ "id": bid }));
    assert!(list(&c, "", "all")[0]["pinboard"].is_null());
    assert_eq!(
        c.call("pinboard.delete", r#"{"id":"pinned"}"#)
            .unwrap_err()
            .code(),
        "InvalidState"
    );
    assert!(c
        .call("clipboard.pin", r#"{"id":"x","pinboard":"nope"}"#)
        .is_err());
}

#[test]
fn pause_forget_and_state() {
    let c = core();
    let a = add(&c, "one", "x");
    let until = dp_core::now_ms() + 60_000;
    assert_eq!(
        call(&c, "clipboard.pause", json!({ "until_ms": until }))["paused_until_ms"],
        json!(until)
    );
    assert!(add(&c, "two", "x").is_null());
    call(&c, "clipboard.pause", json!({ "until_ms": null }));
    add(&c, "three", "x");
    call(&c, "clipboard.forget", json!({ "id": a["id"] }));
    let st = call(&c, "clipboard.state", json!({}));
    assert_eq!(st["count"], 1);
    assert!(st["paused_until_ms"].is_null());
}

#[test]
fn images_go_to_blob_files() {
    let c = core();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(32u32.to_be_bytes());
    png.extend(16u32.to_be_bytes());
    png.extend([0u8; 16]);
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    let item = call(
        &c,
        "clipboard.add",
        json!({ "text": null, "files": [], "image_png_b64": b64,
        "types": ["image/png"], "source_app": "org.gnome.Screenshot" }),
    );
    assert_eq!(item["kind"], "image");
    assert_eq!(
        (item["width"].as_u64(), item["height"].as_u64()),
        (Some(32), Some(16))
    );
    let blob = item["blob"].as_str().unwrap().to_string();
    assert_eq!(std::fs::read(&blob).unwrap(), png);
    call(&c, "clipboard.forget", json!({ "id": item["id"] }));
    assert!(!std::path::Path::new(&blob).exists());
}

#[test]
fn transforms_by_kind() {
    let c = core();
    let link = add(&c, "https://x.com/a?id=1&utm_source=nl", "firefox");
    let names: Vec<String> = call(&c, "clipboard.transforms", json!({ "id": link["id"] }))
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"strip_tracking".to_string()));
    assert!(!names.contains(&"colour_hex".to_string()));
    let out = call(
        &c,
        "clipboard.transform",
        json!({ "id": link["id"], "transform": "strip_tracking" }),
    );
    assert_eq!(out, "https://x.com/a?id=1");
    let err = c.call(
        "clipboard.transform",
        &json!({ "id": link["id"], "transform": "colour_hex" }).to_string(),
    );
    assert_eq!(err.unwrap_err().code(), "InvalidState");
}

#[test]
fn retention_caps_unpinned_items() {
    let mut s = Settings::default();
    s.modules.insert("clipboard".into(), true);
    s.clipboard.max_items = 3;
    let c = Core::in_memory_with(s).unwrap();
    let first = add(&c, "item 0", "x");
    call(
        &c,
        "clipboard.pin",
        json!({ "id": first["id"], "pinboard": "pinned" }),
    );
    for i in 1..=5 {
        add(&c, &format!("item {i}"), "x");
    }
    let all = list(&c, "", "all");
    assert_eq!(all.len(), 4); // 3 newest unpinned + the pinned one
    assert!(all.iter().any(|v| v["id"] == first["id"]));
}

#[test]
fn rich_text_is_kept_next_to_plain_text() {
    let c = core();
    let item = call(
        &c,
        "clipboard.add",
        json!({ "text": "Bold move", "html": "<b>Bold</b> move", "files": [], "image_png_b64": null,
                "types": ["text/html", "text/plain"], "source_app": "firefox" }),
    );
    assert_eq!(item["html"], "<b>Bold</b> move");
    assert_eq!(list(&c, "Bold", "")[0]["html"], "<b>Bold</b> move");
    // No html given: none stored.
    assert!(add(&c, "plain", "firefox")["html"].is_null());
}
