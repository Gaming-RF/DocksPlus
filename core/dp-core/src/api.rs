//! API dispatch: method name + JSON args -> JSON reply + events. Mirrors api/dockplus.api.toml.

use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::core::State;
use crate::error::Error;
use crate::objects::timer::{self, Timer, TimerState};

pub(crate) struct Outcome {
    pub reply: Value,
    pub events: Vec<(&'static str, Value)>,
    /// Timers changed: wake the scheduler to recompute its next deadline.
    pub reschedule: bool,
}

/// Every method dispatch() handles; a test checks this equals the api file.
pub const METHODS: &[&str] = &[
    "timer.start",
    "timer.pause",
    "timer.resume",
    "timer.cancel",
    "timer.dismiss",
    "surface.visible",
    "timer.list",
    "core.version",
];

#[derive(Deserialize)]
struct Start {
    label: String,
    duration_ms: u64,
    surface: String,
}
#[derive(Deserialize)]
struct Id {
    id: String,
}
#[derive(Deserialize)]
struct Visible {
    surface: String,
    visible: bool,
}

fn parse<T: DeserializeOwned>(v: Value) -> Result<T, Error> {
    serde_json::from_value(v).map_err(|e| Error::BadArgs(e.to_string()))
}

fn changed(t: &Timer) -> Outcome {
    let v = serde_json::to_value(t).unwrap_or_default();
    Outcome {
        reply: v.clone(),
        events: vec![("timer.changed", v)],
        reschedule: true,
    }
}

fn ok() -> Value {
    json!({ "ok": true })
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    let db_out = match method {
        "timer.start" => {
            let a: Start = parse(args)?;
            if a.duration_ms == 0 {
                return Err(Error::BadArgs("duration_ms must be > 0".into()));
            }
            let t = Timer::start(st.new_id("t", now), a.label, a.duration_ms, a.surface, now);
            timer::save(&st.store.db, &t)?;
            changed(&t)
        }
        "timer.pause" | "timer.resume" => {
            let a: Id = parse(args)?;
            let mut t = timer::get(&st.store.db, &a.id)?;
            if method == "timer.pause" {
                t.pause(now)?
            } else {
                t.resume(now)?
            }
            timer::save(&st.store.db, &t)?;
            changed(&t)
        }
        "timer.cancel" | "timer.dismiss" => {
            let a: Id = parse(args)?;
            if method == "timer.dismiss"
                && timer::get(&st.store.db, &a.id)?.state != TimerState::Finished
            {
                return Err(Error::InvalidState(format!(
                    "timer {} has not finished",
                    a.id
                )));
            }
            timer::delete(&st.store.db, &a.id)?;
            Outcome {
                reply: ok(),
                events: vec![("timer.removed", json!({ "id": a.id }))],
                reschedule: true,
            }
        }
        "surface.visible" => {
            let a: Visible = parse(args)?;
            st.surfaces.set_visible(&a.surface, a.visible);
            Outcome {
                reply: ok(),
                events: vec![],
                reschedule: false,
            }
        }
        "timer.list" => Outcome {
            reply: serde_json::to_value(timer::list(&st.store.db)?)?,
            events: vec![],
            reschedule: false,
        },
        "core.version" => Outcome {
            reply: json!(crate::API_VERSION),
            events: vec![],
            reschedule: false,
        },
        other => return Err(Error::UnknownMethod(other.to_string())),
    };
    Ok(db_out)
}
