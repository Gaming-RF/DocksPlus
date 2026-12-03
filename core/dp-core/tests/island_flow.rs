//! Island flow: activities follow timers and media, media control reaches the backend, notes, sets; shapes match the api file.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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

/// Collects (topic, payload) events.
fn recorder(c: &Core) -> Arc<Mutex<Vec<(String, Value)>>> {
    let log = Arc::new(Mutex::new(vec![]));
    let l = log.clone();
    c.subscribe(move |e| l.lock().unwrap().push((e.topic.clone(), e.payload.clone())));
    log
}

fn last(log: &Mutex<Vec<(String, Value)>>, topic: &str) -> Option<Value> {
    let g = log.lock().unwrap();
    g.iter()
        .rev()
        .find(|(t, _)| t == topic)
        .map(|(_, v)| v.clone())
}

fn song(playing: bool) -> Value {
    json!({
        "player": "org.mpris.MediaPlayer2.test", "app": "Test", "title": "Song", "artist": "Band",
        "album": "", "art_path": null, "art_url": "", "length_ms": 200000, "position_ms": 1000,
        "position_at_ms": 1, "playing": playing, "can_next": true, "can_prev": true, "can_seek": true
    })
}

#[test]
fn activities_follow_timers_and_media_in_priority_order() {
    let c = Core::in_memory().unwrap();
    let log = recorder(&c);
    let t = call(
        &c,
        "timer.start",
        json!({"label": "Tea", "duration_ms": 60000, "surface": "t"}),
    );
    let ev = last(&log, "island.activities").expect("timer start updates activities");
    assert_eq!(ev["activities"][0]["id"], t["id"]);
    assert_eq!(keys(&ev["activities"][0]), fields("Activity"));

    c.set_media(Some(song(true)));
    assert_eq!(last(&log, "media.changed").unwrap()["now"]["title"], "Song");
    let kinds: Vec<Value> = call(&c, "island.activities", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["kind"].clone())
        .collect();
    assert_eq!(kinds, [json!("timer"), json!("now_playing")]);

    // Same state again: no duplicate events.
    let before = log.lock().unwrap().len();
    c.set_media(Some(song(true)));
    assert_eq!(log.lock().unwrap().len(), before);

    c.set_media(Some(song(false)));
    call(&c, "timer.cancel", json!({"id": t["id"]}));
    assert_eq!(
        last(&log, "island.activities").unwrap()["activities"],
        json!([])
    );
}

#[test]
fn media_control_goes_to_the_backend_for_the_current_player() {
    let c = Core::in_memory().unwrap();
    assert!(
        c.call("media.control", r#"{"action":"toggle"}"#).is_err(),
        "no player yet"
    );
    let seen = Arc::new(Mutex::new(vec![]));
    let s = seen.clone();
    c.set_media_control(Arc::new(move |p: &str, a: &str, pos: Option<u64>| {
        s.lock().unwrap().push((p.to_string(), a.to_string(), pos));
        Ok(())
    }));
    c.set_media(Some(song(true)));
    assert_eq!(
        keys(&call(&c, "media.now", json!({}))),
        fields("NowPlaying")
    );
    call(
        &c,
        "media.control",
        json!({"action": "seek", "position_ms": 5000}),
    );
    assert!(c.call("media.control", r#"{"action":"seek"}"#).is_err());
    assert!(c.call("media.control", r#"{"action":"explode"}"#).is_err());
    assert_eq!(
        *seen.lock().unwrap(),
        [(
            "org.mpris.MediaPlayer2.test".into(),
            "seek".into(),
            Some(5000)
        )]
    );
}

#[test]
fn notes_create_update_list_delete() {
    let c = Core::in_memory().unwrap();
    let log = recorder(&c);
    let a = call(&c, "note.create", json!({"body": "one"}));
    assert_eq!(keys(&a), fields("Note"));
    let b = call(&c, "note.create", json!({"body": "two"}));
    std::thread::sleep(std::time::Duration::from_millis(2));
    call(
        &c,
        "note.update",
        json!({"id": a["id"], "body": "one, edited"}),
    );
    let list = call(&c, "note.list", json!({}));
    assert_eq!(list[0]["body"], "one, edited", "last edited first");
    assert_eq!(list[1]["id"], b["id"]);
    let n = log.lock().unwrap().len();
    call(
        &c,
        "note.update",
        json!({"id": a["id"], "body": "one, edited"}),
    );
    assert_eq!(log.lock().unwrap().len(), n, "unchanged text sends nothing");
    call(&c, "note.delete", json!({"id": b["id"]}));
    assert_eq!(last(&log, "note.removed").unwrap()["id"], b["id"]);
    assert!(c
        .call(
            "note.update",
            &json!({"id": b["id"], "body": "x"}).to_string()
        )
        .is_err());
}

#[test]
fn sets_and_hand_picked_tabs() {
    let c = Core::in_memory().unwrap();
    let s = call(&c, "island.state", json!({}));
    assert_eq!(keys(&s), fields("IslandState"));
    assert_eq!(s["set"], "everyday");
    let dev = call(&c, "island.apply_set", json!({"set": "developer"}));
    assert!(dev["tabs"].as_array().unwrap().contains(&json!("terminal")));
    let picked = call(&c, "island.set_tabs", json!({"tabs": ["timer", "home"]}));
    assert_eq!(picked["tabs"], json!(["home", "timer"]), "catalog order");
    assert_eq!(picked["set"], Value::Null);
    assert!(c.call("island.set_tabs", r#"{"tabs":["nope"]}"#).is_err());
    assert!(c.call("island.apply_set", r#"{"set":"nope"}"#).is_err());
}
