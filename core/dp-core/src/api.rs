//! API dispatch: method name + JSON args -> JSON reply + events. Routes to api_*.rs; mirrors api/dockplus.api.toml.

use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::core::State;
use crate::error::Error;
use crate::{
    api_calendar, api_clipboard, api_dock, api_island, api_lyrics, api_preset, api_settings,
    api_shelf, api_tiles, api_timer, api_todo, api_tools, api_unlock, api_widgets,
};

/// (topic, payload) pairs to emit after the state lock is released.
pub(crate) type Events = Vec<(&'static str, Value)>;

pub(crate) struct Outcome {
    pub reply: Value,
    pub events: Events,
    /// Timers or secret expiries changed: wake the scheduler to recompute its next deadline.
    pub reschedule: bool,
    /// Provider watches changed: wake the hub.
    pub wake_hub: bool,
}

impl Outcome {
    pub fn reply(reply: Value) -> Self {
        Outcome {
            reply,
            events: vec![],
            reschedule: false,
            wake_hub: false,
        }
    }

    pub fn with(reply: Value, events: Events) -> Self {
        Outcome {
            events,
            ..Outcome::reply(reply)
        }
    }

    pub fn rescheduling(mut self) -> Self {
        self.reschedule = true;
        self
    }
}

/// Every method dispatch() handles; a test checks this equals the api file.
pub const METHODS: &[&str] = &[
    "timer.start",
    "timer.pause",
    "timer.resume",
    "timer.cancel",
    "timer.dismiss",
    "timer.list",
    "surface.visible",
    "core.version",
    "provider.watch",
    "module.set",
    "module.list",
    "menubar.set_items",
    "menubar.items",
    "clipboard.add",
    "clipboard.use",
    "clipboard.pin",
    "clipboard.forget",
    "clipboard.clear",
    "clipboard.pause",
    "clipboard.list",
    "clipboard.state",
    "clipboard.transforms",
    "clipboard.transform",
    "pinboard.create",
    "pinboard.delete",
    "pinboard.list",
    "media.control",
    "media.now",
    "island.set_tabs",
    "island.apply_set",
    "island.set_sign",
    "island.set_remote_art",
    "island.state",
    "island.activities",
    "note.create",
    "note.update",
    "note.delete",
    "note.list",
    "dock.set_items",
    "dock.set",
    "dock.apply_starter",
    "dock.app_opened",
    "dock.state",
    "folder.recent",
    "tiles.set",
    "tiles.save_layout",
    "tiles.capture_layout",
    "tiles.restore_layout",
    "tiles.delete_layout",
    "tiles.zones",
    "tiles.layout_places",
    "tiles.place",
    "tiles.state",
    "widgets.add",
    "widgets.update",
    "widgets.remove",
    "widgets.set_appearance",
    "widgets.set_screen_time",
    "widgets.run_command",
    "tiles.grid",
    "widgets.face",
    "tiles.todo_split",
    "widgets.state",
    "widgets.gallery",
    "widgets.faces",
    "unlock.set",
    "preset.state",
    "preset.apply",
    "unlock.state",
    "unlock.liveness",
    "shelf.add",
    "shelf.remove",
    "shelf.clear",
    "shelf.list",
    "awake.set",
    "awake.state",
    "tools.run",
    "counter.get",
    "counter.add",
    "counter.set",
    "colour.add",
    "colour.recent",
    "calendar.set_events",
    "calendar.upcoming",
    "lyrics.now",
    "lyrics.source",
    "lyrics.set_key",
    "stopwatch.start",
    "stopwatch.pause",
    "stopwatch.lap",
    "stopwatch.reset",
    "stopwatch.state",
    "todo.add",
    "todo.set_done",
    "todo.edit",
    "todo.delete",
    "todo.clear_done",
    "todo.list",
    "screentime.focus",
    "screentime.apps",
    "screentime.clear",
];

pub(crate) fn parse<T: DeserializeOwned>(v: Value) -> Result<T, Error> {
    serde_json::from_value(v).map_err(|e| Error::BadArgs(e.to_string()))
}

pub(crate) fn to_json<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or_default()
}

pub(crate) fn ok() -> Value {
    json!({ "ok": true })
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    let area = method.split('.').next().unwrap_or("");
    match area {
        "timer" => api_timer::dispatch(st, method, args, now),
        "clipboard" | "pinboard" => api_clipboard::dispatch(st, method, args, now),
        "island" | "note" | "media" => api_island::dispatch(st, method, args, now),
        "dock" | "folder" => api_dock::dispatch(st, method, args),
        "tiles" => api_tiles::dispatch(st, method, args),
        "widgets" => api_widgets::dispatch(st, method, args, now),
        "unlock" => api_unlock::dispatch(st, method, args),
        "shelf" => api_shelf::dispatch(st, method, args, now),
        "stopwatch" | "todo" => api_todo::dispatch(st, method, args, now),
        "screentime" => crate::api_screentime::dispatch(st, method, args, now),
        "awake" | "colour" | "tools" | "counter" => api_tools::dispatch(st, method, args, now),
        "calendar" => api_calendar::dispatch(st, method, args, now),
        "lyrics" => api_lyrics::dispatch(st, method, args),
        "preset" => api_preset::dispatch_preset(st, method, args, now),
        "surface" | "core" | "provider" | "module" | "menubar" => {
            api_settings::dispatch(st, method, args)
        }
        _ => Err(Error::UnknownMethod(method.to_string())),
    }
}
