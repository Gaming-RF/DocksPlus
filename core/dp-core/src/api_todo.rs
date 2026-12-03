//! API: stopwatch.* (one shared stopwatch) and todo.* (a shared to-do list); every change sends the whole state.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::objects::clip_item::{kv_get, kv_set};
use crate::objects::stopwatch::Stopwatch;
use crate::objects::todo::{self, TodoItem, MAX_ITEMS, MAX_TEXT};

const STOPWATCH_KEY: &str = "stopwatch";

#[derive(Deserialize)]
struct Text {
    text: String,
}
#[derive(Deserialize)]
struct Done {
    id: String,
    done: bool,
}
#[derive(Deserialize)]
struct Edit {
    id: String,
    text: String,
}
#[derive(Deserialize)]
struct Id {
    id: String,
}

pub(crate) fn stopwatch(st: &State) -> Result<Stopwatch, Error> {
    Ok(kv_get(&st.store.db, STOPWATCH_KEY)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(Stopwatch::new))
}

fn text(t: &str) -> Result<String, Error> {
    let t = t.trim();
    if t.is_empty() || t.len() > MAX_TEXT {
        return Err(Error::BadArgs(format!("a to-do is 1 to {MAX_TEXT} bytes")));
    }
    Ok(t.to_string())
}

fn todos_changed(st: &State, reply: Value) -> Result<Outcome, Error> {
    let items = to_json(&todo::list(&st.store.db)?);
    Ok(Outcome::with(
        reply,
        vec![("todo.list", json!({ "items": items }))],
    ))
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    if let Some(action) = method.strip_prefix("stopwatch.") {
        let mut s = stopwatch(st)?;
        match action {
            "state" => return Ok(Outcome::reply(to_json(&s))),
            "start" => s.start(now),
            "pause" => s.pause(now),
            "lap" => s.lap(now)?,
            "reset" => s.reset(),
            _ => return Err(Error::UnknownMethod(method.into())),
        }
        kv_set(
            &st.store.db,
            STOPWATCH_KEY,
            Some(&serde_json::to_string(&s)?),
        )?;
        let v = to_json(&s);
        return Ok(Outcome::with(v.clone(), vec![("stopwatch.state", v)]));
    }
    let db = &st.store.db;
    match method {
        "todo.list" => Ok(Outcome::reply(to_json(&todo::list(db)?))),
        "todo.add" => {
            let a: Text = parse(args)?;
            if todo::count(db)? >= MAX_ITEMS {
                return Err(Error::BadArgs(format!("at most {MAX_ITEMS} to-dos")));
            }
            let t = TodoItem {
                id: st.new_id("d", now),
                text: text(&a.text)?,
                done: false,
                created_at_ms: now,
                done_at_ms: None,
            };
            todo::save(&st.store.db, &t)?;
            todos_changed(st, to_json(&t))
        }
        "todo.set_done" => {
            let a: Done = parse(args)?;
            let mut t = todo::get(db, &a.id)?;
            if t.done != a.done {
                t.done = a.done;
                t.done_at_ms = a.done.then_some(now);
                todo::save(db, &t)?;
            }
            todos_changed(st, to_json(&t))
        }
        "todo.edit" => {
            let a: Edit = parse(args)?;
            let mut t = todo::get(db, &a.id)?;
            t.text = text(&a.text)?;
            todo::save(db, &t)?;
            todos_changed(st, to_json(&t))
        }
        "todo.delete" => {
            let a: Id = parse(args)?;
            if !todo::delete(db, &a.id)? {
                return Err(Error::NotFound(format!("to-do {}", a.id)));
            }
            todos_changed(st, crate::api::ok())
        }
        "todo.clear_done" => {
            let n = todo::clear_done(db)?;
            todos_changed(st, json!({ "count": n }))
        }
        _ => Err(Error::UnknownMethod(method.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::dispatch as call;

    #[test]
    fn todo_flow_and_order() {
        let mut st = State::for_test();
        let a = call(&mut st, "todo.add", json!({ "text": " milk " }), 1)
            .unwrap()
            .reply;
        call(&mut st, "todo.add", json!({ "text": "eggs" }), 2).unwrap();
        assert!(call(&mut st, "todo.add", json!({ "text": "  " }), 3).is_err());
        let out = call(
            &mut st,
            "todo.set_done",
            json!({ "id": a["id"], "done": true }),
            4,
        )
        .unwrap();
        let items = &out.events[0].1["items"];
        assert_eq!(
            (items[0]["text"].as_str(), items[1]["text"].as_str()),
            (Some("eggs"), Some("milk"))
        );
        assert_eq!(items[1]["done_at_ms"], 4);
        let out = call(&mut st, "todo.clear_done", json!({}), 5).unwrap();
        assert_eq!(out.reply["count"], 1);
    }

    #[test]
    fn stopwatch_persists() {
        let mut st = State::for_test();
        call(&mut st, "stopwatch.start", json!({}), 1_000).unwrap();
        let out = call(&mut st, "stopwatch.pause", json!({}), 3_500).unwrap();
        assert_eq!(
            (out.reply["elapsed_ms"].as_u64(), out.events[0].0),
            (Some(2_500), "stopwatch.state")
        );
        assert_eq!(
            call(&mut st, "stopwatch.state", json!({}), 9_000)
                .unwrap()
                .reply["state"],
            "paused"
        );
    }
}
