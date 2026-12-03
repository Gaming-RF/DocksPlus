//! API: dock.* (items, settings, starter docks from catalog/presets, recents) and folder.recent.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{ok, parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::folders;
use crate::objects::clip_item::{kv_get, kv_set};
use crate::settings::{DockItem, DockPrefs};

const WIDGETS: &str = include_str!("../../../catalog/widgets.toml");
/// Starter docks = presets (a test checks every catalog/presets file is here).
pub(crate) const PRESETS: &[(&str, &str)] = &[
    (
        "everyday",
        include_str!("../../../catalog/presets/everyday.json"),
    ),
    (
        "developer",
        include_str!("../../../catalog/presets/developer.json"),
    ),
    (
        "designer",
        include_str!("../../../catalog/presets/designer.json"),
    ),
    (
        "student",
        include_str!("../../../catalog/presets/student.json"),
    ),
    (
        "sysmon",
        include_str!("../../../catalog/presets/sysmon.json"),
    ),
    (
        "minimal",
        include_str!("../../../catalog/presets/minimal.json"),
    ),
];
const RECENTS_KEY: &str = "dock.recents";
const RECENTS_KEPT: usize = 20;
const KINDS: &[&str] = &["app", "widget", "folder", "separator"];

/// Widget ids that can be dock tiles (surfaces include "dock").
pub(crate) fn dock_widgets() -> Vec<String> {
    let root: toml::Value = toml::from_str(WIDGETS).expect("widgets.toml");
    let all = root["widget"].as_array().cloned().unwrap_or_default();
    all.iter()
        .filter(|w| {
            w["surfaces"]
                .as_array()
                .is_some_and(|s| s.iter().any(|x| x.as_str() == Some("dock")))
        })
        .filter_map(|w| w["id"].as_str().map(str::to_string))
        .collect()
}

/// A starter's dock tiles, keeping only real dock widgets.
pub(crate) fn starter_tiles(id: &str) -> Option<Vec<String>> {
    let (_, src) = PRESETS.iter().find(|(p, _)| *p == id)?;
    let v: Value = serde_json::from_str(src).ok()?;
    let known = dock_widgets();
    let tiles = v["dock"]
        .as_array()?
        .iter()
        .filter_map(|t| t.as_str())
        .filter(|t| known.iter().any(|k| k == t));
    Some(tiles.map(str::to_string).collect())
}

fn recents(st: &State) -> Vec<String> {
    kv_get(&st.store.db, RECENTS_KEY)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn state(st: &State) -> Value {
    let d = &st.settings.dock;
    json!({ "items": d.items, "settings": d.prefs, "recents": recents(st), "apps_seeded": d.apps_seeded, "starter": d.starter })
}

fn saved(st: &State) -> Result<Outcome, Error> {
    st.save_settings()?;
    let v = state(st);
    Ok(Outcome::with(v.clone(), vec![("dock.state", v)]))
}

fn clean(items: Vec<DockItem>) -> Result<Vec<DockItem>, Error> {
    let widgets = dock_widgets();
    let mut out: Vec<DockItem> = vec![];
    for i in items {
        if !KINDS.contains(&i.kind.as_str()) {
            return Err(Error::BadArgs(format!("dock item kind {}", i.kind)));
        }
        if i.kind == "widget" && !widgets.contains(&i.id) {
            return Err(Error::NotFound(format!("dock widget {}", i.id)));
        }
        if i.kind != "separator" && i.id.is_empty() {
            return Err(Error::BadArgs(format!("{} item needs an id", i.kind)));
        }
        // Separators may repeat (but never twice in a row); everything else once.
        let dup = if i.kind == "separator" {
            out.last().is_some_and(|l| l.kind == "separator")
        } else {
            out.contains(&i)
        };
        if !dup {
            out.push(i);
        }
    }
    Ok(out)
}

fn clamp(mut p: DockPrefs) -> Result<DockPrefs, Error> {
    let one_of = |v: &str, ok: &[&str], what: &str| {
        if ok.contains(&v) {
            Ok(())
        } else {
            Err(Error::BadArgs(format!("{what} {v}")))
        }
    };
    one_of(&p.position, &["bottom", "left", "right"], "position")?;
    one_of(&p.animation, &["genie", "scale", "none"], "animation")?;
    one_of(&p.overflow, &["pages", "stack"], "overflow")?;
    p.size = p.size.clamp(32, 96);
    p.magnify = if p.magnify.is_finite() {
        p.magnify.clamp(1.0, 2.0)
    } else {
        1.0
    };
    p.recent_count = p.recent_count.min(10);
    Ok(p)
}

#[derive(Deserialize)]
struct Items {
    items: Vec<DockItem>,
}
#[derive(Deserialize)]
struct Set {
    settings: DockPrefs,
}
#[derive(Deserialize)]
struct Starter {
    starter: String,
}
#[derive(Deserialize)]
struct Opened {
    app: String,
}
#[derive(Deserialize)]
struct Recent {
    path: String,
    query: String,
    limit: u32,
}

pub(crate) fn dispatch(st: &mut State, method: &str, args: Value) -> Result<Outcome, Error> {
    Ok(match method {
        "dock.state" => Outcome::reply(state(st)),
        "dock.set_items" => {
            let a: Items = parse(args)?;
            st.settings.dock.items = clean(a.items)?;
            st.settings.dock.apps_seeded = true;
            saved(st)?
        }
        "dock.set" => {
            let a: Set = parse(args)?;
            st.settings.dock.prefs = clamp(a.settings)?;
            saved(st)?
        }
        "dock.apply_starter" => {
            let a: Starter = parse(args)?;
            let tiles = starter_tiles(&a.starter)
                .ok_or_else(|| Error::NotFound(format!("starter dock {}", a.starter)))?;
            let d = &mut st.settings.dock;
            d.items.retain(|i| i.kind != "widget");
            d.items
                .extend(tiles.iter().map(|t| DockItem::new("widget", t)));
            d.items = clean(std::mem::take(&mut d.items))?;
            d.starter = Some(a.starter);
            saved(st)?
        }
        "dock.app_opened" => {
            let a: Opened = parse(args)?;
            let mut list = recents(st);
            if list.first() == Some(&a.app) {
                return Ok(Outcome::reply(ok()));
            }
            list.retain(|x| *x != a.app);
            list.insert(0, a.app);
            list.truncate(RECENTS_KEPT);
            kv_set(
                &st.store.db,
                RECENTS_KEY,
                Some(&serde_json::to_string(&list)?),
            )?;
            Outcome::with(ok(), vec![("dock.state", state(st))])
        }
        "folder.recent" => {
            let a: Recent = parse(args)?;
            Outcome::reply(to_json(&folders::recent(
                &a.path,
                &a.query,
                a.limit as usize,
            )?))
        }
        other => return Err(Error::UnknownMethod(other.to_string())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starters_only_keep_dock_widgets() {
        assert_eq!(
            starter_tiles("everyday").unwrap(),
            ["clock", "up_next", "now_playing", "timer", "battery"]
        );
        // sysmon lists temp_fans, which is a desktop-only widget.
        assert!(!starter_tiles("sysmon")
            .unwrap()
            .contains(&"temp_fans".to_string()));
        assert_eq!(starter_tiles("minimal").unwrap(), Vec::<String>::new());
        assert!(starter_tiles("nope").is_none());
        assert_eq!(dock_widgets().len(), 47);
    }

    #[test]
    fn every_preset_file_is_a_starter() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/presets");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| {
                e.file_name()
                    .to_string_lossy()
                    .trim_end_matches(".json")
                    .to_string()
            })
            .collect();
        let mut ours: Vec<String> = PRESETS.iter().map(|(p, _)| p.to_string()).collect();
        files.sort();
        ours.sort();
        assert_eq!(files, ours);
    }

    #[test]
    fn items_are_cleaned_and_prefs_clamped() {
        let it = |k: &str, id: &str| DockItem::new(k, id);
        let got = clean(vec![
            it("app", "a"),
            it("app", "a"),
            it("separator", ""),
            it("separator", ""),
            it("widget", "clock"),
        ])
        .unwrap();
        assert_eq!(
            got,
            [it("app", "a"), it("separator", ""), it("widget", "clock")]
        );
        assert!(clean(vec![it("widget", "temp_fans")]).is_err());
        assert!(clean(vec![it("app", "")]).is_err());
        let p = clamp(DockPrefs {
            size: 500,
            magnify: 9.0,
            ..DockPrefs::default()
        })
        .unwrap();
        assert_eq!((p.size, p.magnify), (96, 2.0));
        assert!(clamp(DockPrefs {
            position: "top".into(),
            ..DockPrefs::default()
        })
        .is_err());
    }
}
