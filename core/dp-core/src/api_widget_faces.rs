//! Widget faces: gathers what faces read (provider samples, objects, calendar, screen time, jobs) and asks core/dp-widgets.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::api::to_json;
use crate::core::State;
use crate::error::Error;
use crate::folders;
use crate::objects::{note, timer};
use crate::settings::WidgetInstance;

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

/// Everything faces may read, gathered once per widgets.faces call.
pub(crate) fn inputs(st: &State, now: i64, offset_min: i64) -> Result<dp_widgets::Inputs, Error> {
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

fn appearance(st: &State, dark: bool) -> String {
    match st.settings.widgets.appearance.as_str() {
        "auto" if dark => "dark".into(),
        "auto" => "light".into(),
        a => a.into(),
    }
}

/// One instance's face (its options, photos, jobs and command results added to the shared inputs).
fn instance_face(
    st: &mut State,
    w: &WidgetInstance,
    appearance: &str,
    base: &dp_widgets::Inputs,
    now: i64,
) -> Result<Option<dp_widgets::Face>, Error> {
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
    Ok(
        dp_widgets::face(&w.widget, &w.size, appearance, &opts, &i).map(|mut f| {
            f.id = w.id.clone();
            f
        }),
    )
}

pub(crate) fn faces(st: &mut State, dark: bool, offset_min: i64, now: i64) -> Result<Value, Error> {
    let base = inputs(st, now, offset_min)?;
    let appearance = appearance(st, dark);
    let mut out = vec![];
    for w in st.settings.widgets.instances.clone() {
        out.extend(instance_face(st, &w, &appearance, &base, now)?);
    }
    Ok(to_json(&out))
}

/// A face for a widget that is not on the desktop (a dock tile's card): default options.
pub(crate) fn loose_face(
    st: &mut State,
    widget: &str,
    size: &str,
    dark: bool,
    offset_min: i64,
    now: i64,
) -> Result<Value, Error> {
    let base = inputs(st, now, offset_min)?;
    let appearance = appearance(st, dark);
    let w = WidgetInstance {
        id: format!("dock.{widget}"),
        widget: widget.into(),
        size: size.into(),
        monitor: 0,
        x: 0,
        y: 0,
        options: vec![],
    };
    Ok(instance_face(st, &w, &appearance, &base, now)?.map_or(Value::Null, |f| to_json(&f)))
}
