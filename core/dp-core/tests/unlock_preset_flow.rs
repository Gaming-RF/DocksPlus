//! Unlock + preset flows: unlock off by default and fails closed; every preset applies (never touching unlock); first run ends.

use std::collections::BTreeSet;
use std::path::PathBuf;

use dp_core::Core;
use serde_json::{json, Value};

fn call(c: &Core, m: &str, a: Value) -> Result<Value, String> {
    c.call(m, &a.to_string())
        .map(|s| serde_json::from_str(&s).unwrap())
        .map_err(|e| e.to_string())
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

#[test]
fn unlock_is_off_by_default_and_fails_closed() {
    let d = tempfile::tempdir().unwrap();
    let c = Core::open(&d.path().join("core.sqlite")).unwrap();
    let s = call(&c, "unlock.state", json!({})).unwrap();
    let keys: BTreeSet<String> = s.as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, fields("UnlockState"));
    assert_eq!(
        (
            s["on"].as_bool(),
            s["ready"].as_bool(),
            s["blocked"].as_str()
        ),
        (Some(false), Some(false), Some("off"))
    );
    assert!(call(&c, "unlock.set", json!({ "strictness": "lax" })).is_err());
    let s = call(&c, "unlock.set", json!({ "strictness": "strict" })).unwrap();
    assert_eq!(s["strictness"], "strict");
    call(&c, "module.set", json!({ "id": "unlock", "on": true })).unwrap();
    let s = call(&c, "unlock.state", json!({})).unwrap();
    assert_eq!(s["on"], true);
    // Turning it on never makes it ready by itself: Howdy, an IR camera and the gate decide.
    if s["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["ok"] == false)
    {
        assert_eq!(s["ready"], false);
        assert!(!s["blocked_text"].as_str().unwrap().is_empty());
    }
    let frame = json!({ "t_ms": 0, "points": vec![0.0; 22], "ir_face": null, "moire": 0.0, "glare": 0.0, "bezel": false });
    let v = call(
        &c,
        "unlock.liveness",
        json!({ "frames": [frame], "strictness": "standard", "steps": [] }),
    )
    .unwrap();
    assert_eq!(
        (v["live"].as_bool(), v["verdict"].as_str()),
        (Some(false), Some("unsure"))
    );
    assert!(call(&c, "unlock.liveness", json!({ "frames": [], "strictness": "standard", "steps": [{ "turn": "up", "shown_ms": 1 }] })).is_err());
    let settings = std::fs::read_to_string(d.path().join("settings.toml")).unwrap();
    assert!(
        settings.contains("unlock = true") && settings.contains("strictness = \"strict\""),
        "the PAM gate reads these keys"
    );
}

#[test]
fn every_preset_applies_and_first_run_ends() {
    let c = Core::in_memory().unwrap();
    let s = call(&c, "preset.state", json!({})).unwrap();
    let keys: BTreeSet<String> = s.as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, fields("PresetState"));
    assert_eq!(s["first_run"], true);
    let ids: Vec<String> = s["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids.len(), 6);
    call(&c, "module.set", json!({ "id": "unlock", "on": true })).unwrap();
    for id in &ids {
        let s = call(&c, "preset.apply", json!({ "id": id })).unwrap();
        assert_eq!(
            (s["first_run"].as_bool(), s["current"].as_str()),
            (Some(false), Some(id.as_str()))
        );
        let wanted: Vec<&str> = s["presets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == *id)
            .unwrap()["modules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_str().unwrap())
            .collect();
        for m in call(&c, "module.list", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
        {
            let mid = m["id"].as_str().unwrap();
            let on = m["on"].as_bool().unwrap();
            if mid == "unlock" {
                assert!(on, "a preset never touches face unlock");
            } else {
                assert_eq!(on, wanted.contains(&mid), "{id}: {mid}");
            }
        }
    }
    assert!(call(&c, "preset.apply", json!({ "id": "nope" })).is_err());
    let fresh = Core::in_memory().unwrap();
    let before = call(&fresh, "module.list", json!({})).unwrap();
    let s = call(&fresh, "preset.apply", json!({ "id": "keep" })).unwrap();
    assert_eq!(s["first_run"], false);
    assert_eq!(
        call(&fresh, "module.list", json!({})).unwrap(),
        before,
        "keep changes nothing"
    );
}
