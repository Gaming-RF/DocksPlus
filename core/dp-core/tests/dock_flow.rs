//! Dock flow: first-run seeding, starters keep apps, recents, settings clamp; shapes match the api file.

use std::collections::BTreeSet;
use std::path::PathBuf;

use dp_core::Core;
use serde_json::{json, Value};

fn call(c: &Core, m: &str, a: Value) -> Value {
    serde_json::from_str(&c.call(m, &a.to_string()).unwrap()).unwrap()
}

fn fields(name: &str) -> BTreeSet<String> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../api/dockplus.api.toml");
    let api: toml::Value = toml::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    api["type"][name]
        .as_table()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn seed_apps_then_starter_keeps_them() {
    let c = Core::in_memory().unwrap();
    let s = call(&c, "dock.state", json!({}));
    assert_eq!(keys(&s), fields("DockState"));
    assert_eq!(keys(&s["settings"]), fields("DockSettings"));
    assert_eq!(keys(&s["items"][0]), fields("DockItem"));
    assert_eq!(s["apps_seeded"], false);

    // A shell seeds the platform favourites in front of the default items.
    let mut items = vec![json!({"kind": "app", "id": "org.gnome.Nautilus.desktop"})];
    items.extend(s["items"].as_array().unwrap().iter().cloned());
    let seeded = call(&c, "dock.set_items", json!({ "items": items }));
    assert_eq!(seeded["apps_seeded"], true);

    let dev = call(&c, "dock.apply_starter", json!({"starter": "developer"}));
    let list = dev["items"].as_array().unwrap();
    assert_eq!(list[0]["id"], "org.gnome.Nautilus.desktop", "apps stay");
    assert!(list.iter().any(|i| i["id"] == "downloads"), "folders stay");
    assert!(list.iter().any(|i| i["id"] == "git") && !list.iter().any(|i| i["id"] == "clock"));
    assert_eq!(dev["starter"], "developer");
}

#[test]
fn recents_newest_first_without_duplicates() {
    let c = Core::in_memory().unwrap();
    for a in ["a.desktop", "b.desktop", "a.desktop"] {
        call(&c, "dock.app_opened", json!({ "app": a }));
    }
    assert_eq!(
        call(&c, "dock.state", json!({}))["recents"],
        json!(["a.desktop", "b.desktop"])
    );
}

#[test]
fn settings_are_clamped_and_validated() {
    let c = Core::in_memory().unwrap();
    let mut s = call(&c, "dock.state", json!({}))["settings"].clone();
    s["size"] = json!(10);
    s["position"] = json!("left");
    let back = call(&c, "dock.set", json!({ "settings": s.clone() }));
    assert_eq!(
        (
            back["settings"]["size"].clone(),
            back["settings"]["position"].clone()
        ),
        (json!(32), json!("left"))
    );
    s["overflow"] = json!("sideways");
    assert!(c
        .call("dock.set", &json!({ "settings": s }).to_string())
        .is_err());
}

#[test]
fn folder_recent_lists_files() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("report.pdf"), "x").unwrap();
    let c = Core::in_memory().unwrap();
    let l = call(
        &c,
        "folder.recent",
        json!({"path": d.path(), "query": "", "limit": 5}),
    );
    assert_eq!(keys(&l[0]), fields("FileEntry"));
    assert_eq!(l[0]["kind"], "document");
}
