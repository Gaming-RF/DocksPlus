//! API: widgets.* (placed desktop widgets in settings, appearance, gallery, faces via core/dp-widgets).

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::settings::WidgetInstance;

const MAX_INSTANCES: usize = 40;
const APPEARANCES: &[&str] = &["auto", "light", "dark", "clear", "tinted"];
fn os() -> &'static str {
    if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    }
}

fn state(st: &State) -> Value {
    to_json(
        &json!({ "appearance": st.settings.widgets.appearance, "instances": st.settings.widgets.instances, "screen_time": st.settings.widgets.screen_time }),
    )
}

fn saved(st: &State) -> Result<Outcome, Error> {
    st.save_settings()?;
    let v = state(st);
    Ok(Outcome::with(v.clone(), vec![("widgets.state", v)]))
}

/// The widget exists on this platform's desktop and has that size.
fn check(w: &WidgetInstance) -> Result<(), Error> {
    let def = dp_widgets::desk(os())
        .into_iter()
        .find(|d| d.id == w.widget)
        .ok_or_else(|| Error::NotFound(format!("desktop widget {}", w.widget)))?;
    if !def.sizes.contains(&w.size) {
        return Err(Error::BadArgs(format!(
            "{} comes in {}, not {}",
            w.widget,
            def.sizes.join("/"),
            w.size
        )));
    }
    Ok(())
}

#[derive(Deserialize)]
struct Add {
    widget: String,
    size: String,
    monitor: u32,
    x: i64,
    y: i64,
}
#[derive(Deserialize)]
struct Update {
    instance: WidgetInstance,
}
#[derive(Deserialize)]
struct Id {
    id: String,
}
#[derive(Deserialize)]
struct Appearance {
    appearance: String,
}
#[derive(Deserialize)]
struct Faces {
    dark: bool,
    utc_offset_min: i64,
}
#[derive(Deserialize)]
struct OneFace {
    widget: String,
    size: String,
    dark: bool,
    utc_offset_min: i64,
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    Ok(match method {
        "widgets.state" => Outcome::reply(state(st)),
        "widgets.gallery" => {
            let defs: Vec<Value> = dp_widgets::desk(os())
                .into_iter()
                .map(|d| json!({ "id": d.id, "name": d.name, "group": d.group, "sizes": d.sizes, "options": d.options }))
                .collect();
            Outcome::reply(Value::Array(defs))
        }
        "widgets.face" => {
            let a: OneFace = parse(args)?;
            Outcome::reply(crate::api_widget_faces::loose_face(
                st,
                &a.widget,
                &a.size,
                a.dark,
                a.utc_offset_min,
                now,
            )?)
        }
        "widgets.faces" => {
            let a: Faces = parse(args)?;
            if st
                .settings
                .widgets
                .instances
                .iter()
                .any(|w| w.widget == "lyrics")
            {
                crate::api_lyrics::dispatch(st, "lyrics.now", Value::Null)?; // fetches once per track
            }
            Outcome::reply(crate::api_widget_faces::faces(
                st,
                a.dark,
                a.utc_offset_min,
                now,
            )?)
        }
        "widgets.add" => {
            let a: Add = parse(args)?;
            if st.settings.widgets.instances.len() >= MAX_INSTANCES {
                return Err(Error::BadArgs(format!("at most {MAX_INSTANCES} widgets")));
            }
            let w = WidgetInstance {
                id: st.new_id("w", now),
                widget: a.widget,
                size: a.size,
                monitor: a.monitor,
                x: a.x,
                y: a.y,
                options: vec![],
            };
            check(&w)?;
            st.settings.widgets.instances.push(w.clone());
            let out = saved(st)?;
            Outcome::with(to_json(&w), out.events)
        }
        "widgets.update" => {
            let a: Update = parse(args)?;
            check(&a.instance)?;
            let slot = st
                .settings
                .widgets
                .instances
                .iter_mut()
                .find(|w| w.id == a.instance.id)
                .ok_or_else(|| Error::NotFound(format!("widget {}", a.instance.id)))?;
            *slot = a.instance;
            saved(st)?
        }
        "widgets.remove" => {
            let a: Id = parse(args)?;
            let list = &mut st.settings.widgets.instances;
            let before = list.len();
            list.retain(|w| w.id != a.id);
            if list.len() == before {
                return Err(Error::NotFound(format!("widget {}", a.id)));
            }
            saved(st)?
        }
        "widgets.set_appearance" => {
            let a: Appearance = parse(args)?;
            if !APPEARANCES.contains(&a.appearance.as_str()) {
                return Err(Error::BadArgs(format!("appearance {}", a.appearance)));
            }
            st.settings.widgets.appearance = a.appearance;
            saved(st)?
        }
        "widgets.run_command" => return crate::api_jobs::run_command(st, args, now),
        "widgets.set_screen_time" => {
            #[derive(Deserialize)]
            struct On {
                on: bool,
            }
            let a: On = parse(args)?;
            st.settings.widgets.screen_time = a.on;
            if !a.on {
                st.focus = None; // the open stretch is dropped, not written
            }
            saved(st)?
        }
        other => return Err(Error::UnknownMethod(other.to_string())),
    })
}
