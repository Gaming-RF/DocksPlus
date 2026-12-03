//! API: widgets.* (placed desktop widgets in settings, appearance, gallery, faces via core/dp-widgets).

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::folders;
use crate::objects::{note, timer};
use crate::settings::WidgetInstance;

const MAX_INSTANCES: usize = 40;
const APPEARANCES: &[&str] = &["auto", "light", "dark", "clear", "tinted"];
/// Providers a face may read (BatterySample etc. by id).
const PROVIDERS: &[&str] = &[
    "battery",
    "cpu",
    "memory",
    "disk",
    "net",
    "processes",
    "devices",
    "sensors",
    "wifi",
    "backups",
    "ai_usage",
    "devservers",
    "docker",
];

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

/// Everything faces may read, gathered once per widgets.faces call.
fn inputs(st: &State, now: i64, offset_min: i64) -> Result<dp_widgets::Inputs, Error> {
    let mut samples = BTreeMap::new();
    for p in PROVIDERS {
        if let Some(v) = st.hub.last(p) {
            samples.insert(p.to_string(), v.clone());
        }
    }
    Ok(dp_widgets::Inputs {
        now_ms: now,
        offset_min,
        samples,
        timers: timer::list(&st.store.db)?.iter().map(to_json).collect(),
        notes: note::list(&st.store.db)?.iter().map(to_json).collect(),
        media: st.media.clone(),
        photos: vec![],
        calendar: crate::api_calendar::upcoming(&st.calendar, now)
            .iter()
            .map(to_json)
            .collect(),
        // Only the current track's lyrics (a lyrics widget asks for them, see "widgets.faces").
        lyrics: st
            .lyrics
            .as_ref()
            .filter(|l| Some(&l.track) == crate::api_lyrics::track_key(st.media.as_ref()).as_ref())
            .map(to_json),
        photo_dates: vec![],
        stopwatch: Some(to_json(&crate::api_todo::stopwatch(st)?)),
        instance: String::new(),
        jobs: Default::default(),
        usage: crate::api_screentime::to_rows(&crate::api_screentime::stretches(
            st,
            now - 8 * 86_400_000,
            now,
        )?),
        todos: crate::objects::todo::list(&st.store.db)?
            .iter()
            .map(to_json)
            .collect(),
    })
}

fn faces(st: &mut State, dark: bool, offset_min: i64, now: i64) -> Result<Value, Error> {
    let base = inputs(st, now, offset_min)?;
    let chosen = st.settings.widgets.appearance.clone();
    let appearance = match chosen.as_str() {
        "auto" if dark => "dark",
        "auto" => "light",
        a => a,
    };
    let mut out = vec![];
    for w in st.settings.widgets.instances.clone() {
        let opts: Vec<(String, String)> = w
            .options
            .iter()
            .map(|o| (o.key.clone(), o.value.clone()))
            .collect();
        let mut i = base.clone();
        i.instance = w.id.clone();
        for j in dp_widgets::jobs::for_widget(&w.widget, &opts) {
            if let Some(v) = crate::api_jobs::want(st, j.kind, &j.arg, j.ttl_s, now) {
                i.jobs.insert(j.key(), v);
            }
        }
        if w.widget == "commands" {
            for c in dp_widgets::jobs::commands(&opts) {
                let k = dp_widgets::jobs::key("shell", &c);
                if let Some(v) = st.jobs.get(&k).and_then(|e| e.result.clone()) {
                    i.jobs.insert(k, v);
                }
            }
        }
        if let Some(dir) = dp_widgets::opt(&opts, "folder") {
            // Photo frame: newest 200 pictures of its folder (read-only listing).
            i.photos = folders::recent(dir, "", 200)?
                .into_iter()
                .filter(|f| f.kind == "image")
                .map(|f| f.path)
                .collect();
        }
        if w.widget == "on_this_day" {
            // Its folder (default: Pictures), newest 2000 pictures with their dates (read-only listing).
            let dir = dp_widgets::opt(&opts, "path")
                .map(str::to_string)
                .unwrap_or_else(|| {
                    dp_files::places::user_dir("PICTURES", "Pictures")
                        .to_string_lossy()
                        .into_owned()
                });
            i.photo_dates = folders::recent(&dir, "", 2000)
                .unwrap_or_default()
                .into_iter()
                .filter(|f| f.kind == "image")
                .map(|f| (f.path, f.modified_ms))
                .collect();
        }
        if let Some(mut f) = dp_widgets::face(&w.widget, &w.size, appearance, &opts, &i) {
            f.id = w.id.clone();
            out.push(f);
        }
    }
    Ok(to_json(&out))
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
            Outcome::reply(faces(st, a.dark, a.utc_offset_min, now)?)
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
