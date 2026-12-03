//! API: preset.* (first run + persona presets from catalog/presets): one call sets modules, dock tiles, island set, menu bar.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{dispatch, parse, Outcome};
use crate::api_dock::PRESETS;
use crate::core::State;
use crate::error::Error;

/// `preset.apply` with this id finishes first run and changes nothing.
pub(crate) const KEEP: &str = "keep";
/// Never switched by a preset (face unlock is always the user's own choice).
const UNTOUCHED: &[&str] = &["unlock"];

#[derive(Deserialize)]
struct Preset {
    id: String,
    name: String,
    blurb: String,
    modules: Vec<String>,
    island_set: String,
    menubar: Vec<String>,
}

#[derive(Deserialize)]
struct Apply {
    id: String,
}

fn presets() -> Vec<Preset> {
    PRESETS
        .iter()
        .map(|(_, src)| serde_json::from_str(src).expect("catalog/presets json"))
        .collect()
}

pub(crate) fn state(st: &State) -> Value {
    let list: Vec<Value> = presets()
        .iter()
        .map(|p| json!({ "id": p.id, "name": p.name, "blurb": p.blurb, "modules": p.modules }))
        .collect();
    json!({
        "first_run": st.settings.preset.is_none(),
        "current": st.settings.preset.clone().unwrap_or_default(),
        "presets": list,
    })
}

pub(crate) fn dispatch_preset(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    Ok(match method {
        "preset.state" => Outcome::reply(state(st)),
        "preset.apply" => {
            let a: Apply = parse(args)?;
            let mut events = vec![];
            if a.id != KEEP {
                let p = presets()
                    .into_iter()
                    .find(|p| p.id == a.id)
                    .ok_or_else(|| Error::NotFound(format!("preset {}", a.id)))?;
                let mut run = |m: &str, v: Value| -> Result<(), Error> {
                    events.extend(dispatch(st, m, v, now)?.events);
                    Ok(())
                };
                let ids: Vec<String> = crate::api_settings::module_ids();
                for id in ids.iter().filter(|id| !UNTOUCHED.contains(&id.as_str())) {
                    run(
                        "module.set",
                        json!({ "id": id, "on": p.modules.contains(id) }),
                    )?;
                }
                run("dock.apply_starter", json!({ "starter": p.id }))?;
                run("island.apply_set", json!({ "set": p.island_set }))?;
                if !p.menubar.is_empty() {
                    run("menubar.set_items", json!({ "items": p.menubar }))?;
                }
            }
            st.settings.preset = Some(a.id);
            st.save_settings()?;
            let v = state(st);
            events.push(("preset.state", v.clone()));
            Outcome::with(v, events)
        }
        other => return Err(Error::UnknownMethod(other.to_string())),
    })
}
