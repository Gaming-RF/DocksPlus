//! API: tiles.* (where a window goes via core/dp-tiles, snap-area switch, saved layouts in the kv table).

use dp_tiles::{snap, tools, Ctx, Rect};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{parse, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::objects::clip_item::{kv_get, kv_set};

const LAYOUTS_KEY: &str = "tiles.layouts";
const LAYOUTS_KEPT: usize = 50;

/// Matches `type.TileWindow` / `type.TileLayout`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct TileWindow {
    app: String,
    title: String,
    rect: Rect,
    monitor: String,
    work: Rect,
}

#[derive(Debug, Clone, Deserialize)]
struct TileMonitor {
    key: String,
    work: Rect,
}

/// Pure: a saved layout on today's displays (same display = same place; gone = scaled onto the first).
fn layout_places(layout: &TileLayout, monitors: &[TileMonitor]) -> Vec<TileWindow> {
    let Some(first) = monitors.first() else {
        return vec![];
    };
    layout
        .windows
        .iter()
        .map(|w| {
            let to = monitors
                .iter()
                .find(|m| m.key == w.monitor)
                .unwrap_or(first);
            let rect = if to.work == w.work {
                w.rect.clamp_into(&to.work)
            } else {
                dp_tiles::carry(w.rect, &w.work, &to.work)
            };
            TileWindow {
                rect,
                monitor: to.key.clone(),
                work: to.work,
                ..w.clone()
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct TileLayout {
    name: String,
    windows: Vec<TileWindow>,
}

fn layouts(st: &State) -> Vec<TileLayout> {
    kv_get(&st.store.db, LAYOUTS_KEY)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn state(st: &State) -> Value {
    let t = &st.settings.tiles;
    json!({
        "snap": t.snap,
        "layouts": layouts(st),
        "grid_cols": t.grid_cols,
        "grid_rows": t.grid_rows,
        "todo_side": t.todo_side,
        "todo_percent": t.todo_percent,
    })
}

fn changed(st: &State) -> Outcome {
    let v = state(st);
    Outcome::with(v.clone(), vec![("tiles.state", v)])
}

fn store_layouts(st: &State, list: &[TileLayout]) -> Result<(), Error> {
    kv_set(
        &st.store.db,
        LAYOUTS_KEY,
        Some(&serde_json::to_string(list)?),
    )
}

#[derive(Deserialize)]
struct Place {
    action: String,
    area: Option<String>,
    window: Rect,
    monitors: Vec<Rect>,
    monitor: u32,
    pre_snap: Option<Rect>,
    previous: Option<String>,
}

/// Pure: the placement for an action (cycled) or a snap area, as the API's TilePlace.
fn place(a: &Place) -> Result<Value, Error> {
    let work = a
        .monitors
        .get(a.monitor as usize)
        .ok_or_else(|| Error::BadArgs(format!("monitor {} of {}", a.monitor, a.monitors.len())))?;
    let action = match &a.area {
        Some(area) => match snap::action(area, work) {
            Some(id) => id,
            None => return Ok(Value::Null),
        },
        None => dp_tiles::cycled(&a.action, a.previous.as_deref()),
    };
    if !dp_tiles::actions().iter().any(|x| x.id == action) {
        return Err(Error::NotFound(format!("tiles action {action}")));
    }
    let ctx = Ctx {
        window: a.window,
        monitors: &a.monitors,
        monitor: a.monitor as usize,
        pre_snap: a.pre_snap,
    };
    Ok(match dp_tiles::apply(&action, &ctx) {
        Some(p) => {
            json!({ "name": dp_tiles::name(&action), "action": action, "rect": p.rect, "monitor": p.monitor })
        }
        None => Value::Null,
    })
}

#[derive(Deserialize)]
struct Zones {
    work: Rect,
    screen: Rect,
}
#[derive(Deserialize)]
struct Places {
    name: String,
    monitors: Vec<TileMonitor>,
}

#[derive(Deserialize)]
struct SetArgs {
    snap: Option<bool>,
    grid_cols: Option<u32>,
    grid_rows: Option<u32>,
    todo_side: Option<String>,
    todo_percent: Option<u32>,
}
#[derive(Deserialize)]
struct Grid {
    work: Rect,
    from_col: u32,
    from_row: u32,
    to_col: u32,
    to_row: u32,
}
#[derive(Deserialize)]
struct Work {
    work: Rect,
}
#[derive(Deserialize)]
struct Save {
    layout: TileLayout,
}
#[derive(Deserialize)]
struct Name {
    name: String,
}

pub(crate) fn dispatch(st: &mut State, method: &str, args: Value) -> Result<Outcome, Error> {
    Ok(match method {
        "tiles.state" => Outcome::reply(state(st)),
        "tiles.place" => Outcome::reply(place(&parse(args)?)?),
        "tiles.grid" => {
            let a: Grid = parse(args)?;
            let t = &st.settings.tiles;
            let r = tools::grid(
                &a.work,
                t.grid_cols,
                t.grid_rows,
                (a.from_col, a.from_row),
                (a.to_col, a.to_row),
            );
            Outcome::reply(json!(r))
        }
        "tiles.todo_split" => {
            let a: Work = parse(args)?;
            let (strip, rest) = tools::todo_split(
                &a.work,
                &st.settings.tiles.todo_side,
                st.settings.tiles.todo_percent,
            );
            Outcome::reply(json!({ "strip": strip, "rest": rest }))
        }
        "tiles.zones" => {
            let a: Zones = parse(args)?;
            let z: Vec<Value> = snap::zones(&a.work, &a.screen)
                .into_iter()
                .map(|(area, rect)| json!({ "area": area, "rect": rect }))
                .collect();
            Outcome::reply(Value::Array(z))
        }
        "tiles.layout_places" => {
            let a: Places = parse(args)?;
            let list = layouts(st);
            let l = list
                .iter()
                .find(|l| l.name == a.name)
                .ok_or_else(|| Error::NotFound(format!("layout {}", a.name)))?;
            Outcome::reply(serde_json::to_value(layout_places(l, &a.monitors))?)
        }
        "tiles.capture_layout" | "tiles.restore_layout" => {
            let a: Name = parse(args)?;
            if method == "tiles.restore_layout" && !layouts(st).iter().any(|l| l.name == a.name) {
                return Err(Error::NotFound(format!("layout {}", a.name)));
            }
            let topic = if method == "tiles.capture_layout" {
                "tiles.capture"
            } else {
                "tiles.restore"
            };
            Outcome::with(
                json!({ "ok": true }),
                vec![(topic, json!({ "name": a.name }))],
            )
        }
        "tiles.set" => {
            let a: SetArgs = parse(args)?;
            let t = &mut st.settings.tiles;
            if let Some(v) = a.snap {
                t.snap = v;
            }
            if let Some(v) = a.grid_cols {
                t.grid_cols = v.clamp(tools::COLS.0, tools::COLS.1);
            }
            if let Some(v) = a.grid_rows {
                t.grid_rows = v.clamp(tools::ROWS.0, tools::ROWS.1);
            }
            if let Some(v) = a.todo_side {
                if v != "left" && v != "right" {
                    return Err(Error::BadArgs(format!("todo side {v}")));
                }
                t.todo_side = v;
            }
            if let Some(v) = a.todo_percent {
                t.todo_percent = v.clamp(10, 50);
            }
            st.save_settings()?;
            changed(st)
        }
        "tiles.save_layout" => {
            let a: Save = parse(args)?;
            if a.layout.name.trim().is_empty() {
                return Err(Error::BadArgs("layout needs a name".into()));
            }
            let mut list = layouts(st);
            if let Some(l) = list.iter_mut().find(|l| l.name == a.layout.name) {
                *l = a.layout;
            } else if list.len() >= LAYOUTS_KEPT {
                return Err(Error::BadArgs(format!("at most {LAYOUTS_KEPT} layouts")));
            } else {
                list.push(a.layout);
            }
            store_layouts(st, &list)?;
            changed(st)
        }
        "tiles.delete_layout" => {
            let a: Name = parse(args)?;
            let mut list = layouts(st);
            let before = list.len();
            list.retain(|l| l.name != a.name);
            if list.len() == before {
                return Err(Error::NotFound(format!("layout {}", a.name)));
            }
            store_layouts(st, &list)?;
            changed(st)
        }
        other => return Err(Error::UnknownMethod(other.to_string())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: Value) -> Place {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn place_cycles_and_maps_snap_areas() {
        let base = json!({ "action": "left_half", "window": {"x":10,"y":10,"w":300,"h":200},
            "monitors": [{"x":0,"y":0,"w":1000,"h":800}], "monitor": 0 });
        let p = place(&args(base.clone())).unwrap();
        assert_eq!(p["rect"], json!({"x":0,"y":0,"w":500,"h":800}));
        assert_eq!(p["name"], "Left half");
        let mut again = base.clone();
        again["previous"] = json!("left_half");
        assert_eq!(place(&args(again)).unwrap()["action"], "first_two_thirds");
        let mut area = base.clone();
        area["area"] = json!("top");
        assert_eq!(place(&args(area)).unwrap()["action"], "maximise");
        let mut restore = base.clone();
        restore["action"] = json!("restore");
        assert_eq!(place(&args(restore)).unwrap(), Value::Null);
        let mut bad = base;
        bad["monitor"] = json!(3);
        assert!(place(&args(bad)).is_err());
    }

    #[test]
    fn layouts_scale_onto_missing_displays() {
        let r = Rect::new;
        let w = |m: &str, rect: Rect, work: Rect| TileWindow {
            app: "a".into(),
            title: "".into(),
            rect,
            monitor: m.into(),
            work,
        };
        let l = TileLayout {
            name: "desk".into(),
            windows: vec![
                w("DP-1", r(2000, 0, 1000, 1000), r(1000, 0, 2000, 1000)),
                w("eDP-1", r(0, 0, 500, 400), r(0, 0, 1000, 800)),
            ],
        };
        let laptop = TileMonitor {
            key: "eDP-1".into(),
            work: r(0, 0, 1000, 800),
        };
        let got = layout_places(&l, &[laptop]);
        // The external display is gone: its right half becomes the laptop's right half.
        assert_eq!(got[0].rect, r(500, 0, 500, 800));
        assert_eq!(got[0].monitor, "eDP-1");
        assert_eq!(got[1].rect, r(0, 0, 500, 400));
        assert!(layout_places(&l, &[]).is_empty());
    }
}
