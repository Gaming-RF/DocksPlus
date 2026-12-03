//! API: timer.* methods (start, pause, resume, cancel, dismiss, list).

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{ok, parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::objects::timer::{self, Timer, TimerState};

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

fn changed(t: &Timer) -> Outcome {
    let v = to_json(t);
    Outcome::with(v.clone(), vec![("timer.changed", v)]).rescheduling()
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    let db = &st.store.db;
    Ok(match method {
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
            let mut t = timer::get(db, &a.id)?;
            if method == "timer.pause" {
                t.pause(now)?
            } else {
                t.resume(now)?
            }
            timer::save(db, &t)?;
            changed(&t)
        }
        "timer.cancel" | "timer.dismiss" => {
            let a: Id = parse(args)?;
            if method == "timer.dismiss" && timer::get(db, &a.id)?.state != TimerState::Finished {
                return Err(Error::InvalidState(format!(
                    "timer {} has not finished",
                    a.id
                )));
            }
            timer::delete(db, &a.id)?;
            Outcome::with(ok(), vec![("timer.removed", json!({ "id": a.id }))]).rescheduling()
        }
        "timer.list" => Outcome::reply(to_json(&timer::list(db)?)),
        other => return Err(Error::UnknownMethod(other.to_string())),
    })
}
