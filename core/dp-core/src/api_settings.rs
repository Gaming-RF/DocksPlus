//! API: surfaces, provider watches, module switches, menu bar items, core.version.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{ok, parse, Outcome};
use crate::core::State;
use crate::error::Error;

const MODULES: &str = include_str!("../../../catalog/modules.toml");
const MENUBAR: &str = include_str!("../../../catalog/menubar.toml");

#[derive(Deserialize)]
struct Visible {
    surface: String,
    visible: bool,
}

#[derive(Deserialize)]
struct Watch {
    provider: String,
    surface: String,
    on: bool,
}

#[derive(Deserialize)]
struct SetModule {
    id: String,
    on: bool,
}

#[derive(Deserialize)]
struct Items {
    items: Vec<String>,
}

/// Ids from a catalog array (`module` / `item`), in file order.
fn catalog_ids(src: &str, key: &str) -> Vec<String> {
    let root: toml::Value = toml::from_str(src).expect("catalog toml");
    root[key]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v["id"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Every module id in catalog/modules.toml order.
pub(crate) fn module_ids() -> Vec<String> {
    catalog_ids(MODULES, "module")
}

fn modules(st: &State) -> Value {
    let list: Vec<Value> = catalog_ids(MODULES, "module")
        .into_iter()
        .map(|id| json!({ "on": st.settings.module_on(&id), "id": id }))
        .collect();
    Value::Array(list)
}

pub(crate) fn dispatch(st: &mut State, method: &str, args: Value) -> Result<Outcome, Error> {
    Ok(match method {
        "surface.visible" => {
            let a: Visible = parse(args)?;
            st.surfaces.set_visible(&a.surface, a.visible);
            if !a.visible {
                st.hub.drop_surface(&a.surface);
            }
            Outcome::reply(ok())
        }
        "provider.watch" => {
            let a: Watch = parse(args)?;
            let wake = st.hub.watch(&a.provider, &a.surface, a.on)?;
            Outcome {
                wake_hub: wake,
                ..Outcome::reply(ok())
            }
        }
        "module.list" => Outcome::reply(modules(st)),
        "module.set" => {
            let a: SetModule = parse(args)?;
            if !catalog_ids(MODULES, "module").contains(&a.id) {
                return Err(Error::NotFound(format!("module {}", a.id)));
            }
            st.settings.modules.insert(a.id.clone(), a.on);
            st.save_settings()?;
            let v = json!({ "id": a.id, "on": a.on });
            Outcome::with(v.clone(), vec![("module.changed", v)])
        }
        "menubar.items" => Outcome::reply(json!(st.settings.menubar.items)),
        "menubar.set_items" => {
            let a: Items = parse(args)?;
            let known = catalog_ids(MENUBAR, "item");
            if let Some(bad) = a.items.iter().find(|i| !known.contains(i)) {
                return Err(Error::NotFound(format!("menu bar item {bad}")));
            }
            let mut items: Vec<String> = vec![];
            for i in a.items {
                if !items.contains(&i) {
                    items.push(i);
                }
            }
            st.settings.menubar.items = items.clone();
            st.save_settings()?;
            Outcome::with(
                json!(items),
                vec![("menubar.items", json!({ "items": items }))],
            )
        }
        "core.version" => Outcome::reply(json!(crate::API_VERSION)),
        other => return Err(Error::UnknownMethod(other.to_string())),
    })
}
