//! API: island.* (tabs, sets, signs, activities), note.* and media.* (now playing + control).

use serde::Deserialize;
use serde_json::{json, Value};

use crate::activities;
use crate::api::{ok, parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::objects::note::{self, Note, MAX_BODY_BYTES};

const TABS: &str = include_str!("../../../catalog/island-tabs.toml");

/// One catalog entry: (id, sets it belongs to / always-on flag).
struct Catalog {
    tabs: Vec<(String, Vec<String>)>,
    signs: Vec<(String, bool)>,
}

fn catalog() -> Catalog {
    let root: toml::Value = toml::from_str(TABS).expect("island-tabs.toml");
    let arr = |k: &str| root[k].as_array().cloned().unwrap_or_default();
    let id = |v: &toml::Value| v["id"].as_str().unwrap_or_default().to_string();
    Catalog {
        tabs: arr("tab")
            .iter()
            .map(|t| {
                let sets = t["sets"].as_array().cloned().unwrap_or_default();
                let sets = sets.iter().filter_map(|s| s.as_str().map(str::to_string));
                (id(t), sets.collect())
            })
            .collect(),
        signs: arr("sign")
            .iter()
            .map(|s| {
                (
                    id(s),
                    s.get("always").and_then(|a| a.as_bool()) == Some(true),
                )
            })
            .collect(),
    }
}

/// Tabs of a set, in catalog order.
pub(crate) fn set_tabs(set: &str) -> Vec<String> {
    let c = catalog();
    let tabs = c
        .tabs
        .into_iter()
        .filter(|(_, sets)| sets.iter().any(|s| s == set));
    tabs.map(|(id, _)| id).collect()
}

fn state(st: &State) -> Value {
    let c = catalog();
    let s = &st.settings.island;
    let tabs: Vec<&String> = c
        .tabs
        .iter()
        .map(|(id, _)| id)
        .filter(|id| s.tabs.contains(id))
        .collect();
    let signs: Vec<&String> = c
        .signs
        .iter()
        .filter(|(id, always)| *always || !s.signs_off.contains(id))
        .map(|(id, _)| id)
        .collect();
    json!({ "tabs": tabs, "set": s.set, "signs": signs, "remote_art": s.remote_art })
}

fn saved(st: &State) -> Result<Outcome, Error> {
    st.save_settings()?;
    let v = state(st);
    Ok(Outcome::with(v.clone(), vec![("island.state", v)]))
}

#[derive(Deserialize)]
struct Tabs {
    tabs: Vec<String>,
}
#[derive(Deserialize)]
struct Set {
    set: String,
}
#[derive(Deserialize)]
struct On {
    on: bool,
}
#[derive(Deserialize)]
struct Sign {
    id: String,
    on: bool,
}
#[derive(Deserialize)]
struct Id {
    id: String,
}
#[derive(Deserialize)]
struct Body {
    body: String,
}
#[derive(Deserialize)]
struct Edit {
    id: String,
    body: String,
}
#[derive(Deserialize)]
struct Control {
    action: String,
    position_ms: Option<u64>,
}

fn check_body(b: &str) -> Result<(), Error> {
    if b.len() > MAX_BODY_BYTES {
        return Err(Error::BadArgs(format!("note over {MAX_BODY_BYTES} bytes")));
    }
    Ok(())
}

fn note_changed(n: &Note) -> Outcome {
    let v = to_json(n);
    Outcome::with(v.clone(), vec![("note.changed", v)])
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    Ok(match method {
        "island.state" => Outcome::reply(state(st)),
        "island.activities" => Outcome::reply(to_json(&activities::current(st))),
        "island.set_tabs" => {
            let a: Tabs = parse(args)?;
            let known: Vec<String> = catalog().tabs.into_iter().map(|(id, _)| id).collect();
            if let Some(bad) = a.tabs.iter().find(|t| !known.contains(t)) {
                return Err(Error::NotFound(format!("island tab {bad}")));
            }
            st.settings.island.tabs = known.into_iter().filter(|t| a.tabs.contains(t)).collect();
            st.settings.island.set = None;
            saved(st)?
        }
        "island.apply_set" => {
            let a: Set = parse(args)?;
            let tabs = set_tabs(&a.set);
            if tabs.is_empty() {
                return Err(Error::NotFound(format!("island set {}", a.set)));
            }
            st.settings.island.tabs = tabs;
            st.settings.island.set = Some(a.set);
            saved(st)?
        }
        "island.set_remote_art" => {
            let a: On = parse(args)?;
            st.settings.island.remote_art = a.on;
            // Switched on mid-track: ask for this track's art now.
            let m = st.media.take();
            st.media = crate::api_art::fill(st, m);
            saved(st)?
        }
        "island.set_sign" => {
            let a: Sign = parse(args)?;
            let always = match catalog().signs.into_iter().find(|(id, _)| *id == a.id) {
                Some((_, always)) => always,
                None => return Err(Error::NotFound(format!("sign {}", a.id))),
            };
            if always && !a.on {
                return Err(Error::InvalidState(format!(
                    "sign {} cannot be turned off",
                    a.id
                )));
            }
            let off = &mut st.settings.island.signs_off;
            off.retain(|s| *s != a.id);
            if !a.on {
                off.push(a.id);
            }
            saved(st)?
        }
        "note.list" => Outcome::reply(to_json(&note::list(&st.store.db)?)),
        "note.create" => {
            let a: Body = parse(args)?;
            check_body(&a.body)?;
            let n = Note {
                id: st.new_id("n", now),
                body: a.body,
                created_at_ms: now,
                updated_at_ms: now,
            };
            note::save(&st.store.db, &n)?;
            note_changed(&n)
        }
        "note.update" => {
            let a: Edit = parse(args)?;
            check_body(&a.body)?;
            let mut n = note::get(&st.store.db, &a.id)?;
            if n.body == a.body {
                return Ok(Outcome::reply(to_json(&n)));
            }
            n.body = a.body;
            n.updated_at_ms = now;
            note::save(&st.store.db, &n)?;
            note_changed(&n)
        }
        "note.delete" => {
            let a: Id = parse(args)?;
            note::delete(&st.store.db, &a.id)?;
            Outcome::with(ok(), vec![("note.removed", json!({ "id": a.id }))])
        }
        "media.now" => Outcome::reply(st.media.clone().unwrap_or(Value::Null)),
        "media.control" => {
            let a: Control = parse(args)?;
            let known = ["play", "pause", "toggle", "next", "prev", "seek"];
            if !known.contains(&a.action.as_str()) {
                return Err(Error::BadArgs(format!("media action {}", a.action)));
            }
            if a.action == "seek" && a.position_ms.is_none() {
                return Err(Error::BadArgs("seek needs position_ms".into()));
            }
            let player = st
                .media
                .as_ref()
                .and_then(|m| m["player"].as_str())
                .map(str::to_string);
            match (&st.media_control, player) {
                (Some(ctl), Some(p)) => {
                    ctl(&p, &a.action, a.position_ms).map_err(Error::InvalidState)?
                }
                _ => return Err(Error::NotFound("media player".into())),
            }
            Outcome::reply(ok())
        }
        other => return Err(Error::UnknownMethod(other.to_string())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::IslandSettings;

    #[test]
    fn default_tabs_are_the_everyday_set() {
        assert_eq!(IslandSettings::default().tabs, set_tabs("everyday"));
        assert_eq!(
            set_tabs("minimal"),
            ["home", "now_playing", "timer", "battery"]
        );
    }

    #[test]
    fn mic_camera_cannot_be_switched_off() {
        let mut st = State::for_test();
        let e = dispatch(
            &mut st,
            "island.set_sign",
            json!({"id": "mic_camera", "on": false}),
            1,
        );
        assert!(matches!(e, Err(Error::InvalidState(_))));
        let o = dispatch(
            &mut st,
            "island.set_sign",
            json!({"id": "caps_lock", "on": false}),
            1,
        )
        .unwrap();
        let signs = o.reply["signs"].as_array().unwrap();
        assert!(signs.contains(&json!("mic_camera")) && !signs.contains(&json!("caps_lock")));
    }
}
