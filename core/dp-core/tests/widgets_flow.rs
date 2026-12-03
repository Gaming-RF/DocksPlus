//! Widgets flow: add / update / remove instances, gallery, faces with the right shape and appearance; bad input refused.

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

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn place_widgets_and_read_their_faces() {
    let c = Core::in_memory().unwrap();
    let gallery = call(&c, "widgets.gallery", json!({})).unwrap();
    assert_eq!(keys(&gallery[0]), fields("WidgetDef"));
    let n = gallery.as_array().unwrap().len();
    assert!(n >= 50, "linux desk widgets: {n}");

    let clock = call(
        &c,
        "widgets.add",
        json!({"widget": "clock", "size": "M", "monitor": 0, "x": 40, "y": 60}),
    )
    .unwrap();
    assert_eq!(keys(&clock), fields("WidgetInstance"));
    let cal = call(
        &c,
        "widgets.add",
        json!({"widget": "calendar_month", "size": "S", "monitor": 0, "x": 40, "y": 260}),
    )
    .unwrap();
    assert!(call(
        &c,
        "widgets.add",
        json!({"widget": "clock", "size": "XL", "monitor": 0, "x": 0, "y": 0})
    )
    .is_err());
    assert!(
        call(
            &c,
            "widgets.add",
            json!({"widget": "counter", "size": "S", "monitor": 0, "x": 0, "y": 0})
        )
        .is_err(),
        "dock-only"
    );

    let faces = call(
        &c,
        "widgets.faces",
        json!({"dark": true, "utc_offset_min": 0}),
    )
    .unwrap();
    assert_eq!(faces.as_array().unwrap().len(), 2);
    assert_eq!(keys(&faces[0]), fields("WidgetFace"));
    assert_eq!(keys(&faces[0]["palette"]), fields("WidgetPalette"));
    assert_eq!(keys(&faces[1]["cells"][0]), fields("WidgetCell"));
    assert_eq!(faces[0]["id"], clock["id"]);
    assert_eq!(faces[0]["kind"], "clock");
    let dark_bg = faces[0]["palette"]["bg"].clone();
    let light = call(
        &c,
        "widgets.faces",
        json!({"dark": false, "utc_offset_min": 0}),
    )
    .unwrap();
    assert_ne!(
        light[0]["palette"]["bg"], dark_bg,
        "auto follows the system"
    );
    call(
        &c,
        "widgets.set_appearance",
        json!({"appearance": "tinted"}),
    )
    .unwrap();
    let tinted = call(
        &c,
        "widgets.faces",
        json!({"dark": true, "utc_offset_min": 0}),
    )
    .unwrap();
    assert_eq!(tinted[0]["palette"]["blur"], true);
    assert!(call(&c, "widgets.set_appearance", json!({"appearance": "neon"})).is_err());

    // Move + world clock option.
    let mut moved = clock.clone();
    moved["x"] = json!(500);
    moved["options"] =
        json!([{"key": "offset", "value": "540"}, {"key": "label", "value": "Tokyo"}]);
    let s = call(&c, "widgets.update", json!({"instance": moved})).unwrap();
    assert_eq!(keys(&s), fields("WidgetsState"));
    assert_eq!(s["instances"][0]["x"], 500);
    let f = call(
        &c,
        "widgets.faces",
        json!({"dark": true, "utc_offset_min": 0}),
    )
    .unwrap();
    assert_eq!(f[0]["title"], "Tokyo");

    let s = call(&c, "widgets.remove", json!({"id": cal["id"]})).unwrap();
    assert_eq!(s["instances"].as_array().unwrap().len(), 1);
    assert!(call(&c, "widgets.remove", json!({"id": "nope"})).is_err());
}
