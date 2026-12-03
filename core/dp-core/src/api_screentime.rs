//! API: screentime.* — a shell reports the focused app (or none when idle / locked); the core keeps the stretches.

use serde::Deserialize;
use serde_json::Value;

use crate::api::{ok, parse, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::objects::usage::{self, Usage};

/// Shorter stretches (alt-tabbing past an app) are not kept.
const MIN_MS: i64 = 2_000;

#[derive(Deserialize)]
struct Focus {
    app_id: String,
    name: String,
    /// The app's desktop-file Categories ("Development;IDE;").
    categories: String,
}
#[derive(Deserialize)]
struct Since {
    since_ms: i64,
}

/// Writes the open stretch (if long enough) and forgets it.
pub(crate) fn close(st: &mut State, now: i64) -> Result<(), Error> {
    if let Some(mut u) = st.focus.take() {
        u.end_ms = now;
        if u.end_ms - u.start_ms >= MIN_MS {
            usage::add(&st.store.db, &u)?;
        }
    }
    Ok(())
}

/// Stored stretches since `since` plus the open one (ending now).
pub(crate) fn stretches(st: &State, since: i64, now: i64) -> Result<Vec<Usage>, Error> {
    let mut out = usage::since(&st.store.db, since)?;
    if let Some(u) = &st.focus {
        out.push(Usage {
            end_ms: now,
            ..u.clone()
        });
    }
    Ok(out)
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    match method {
        "screentime.focus" => {
            let a: Focus = parse(args)?;
            if !st.settings.widgets.screen_time {
                st.focus = None;
                return Ok(Outcome::reply(ok()));
            }
            if st.focus.as_ref().is_some_and(|f| f.app_id == a.app_id) {
                return Ok(Outcome::reply(ok()));
            }
            close(st, now)?;
            if !a.app_id.is_empty() {
                st.focus = Some(Usage {
                    category: dp_widgets::screen::category(&a.categories).into(),
                    app_id: a.app_id,
                    name: a.name,
                    start_ms: now,
                    end_ms: now,
                });
            }
            Ok(Outcome::reply(ok()))
        }
        "screentime.apps" => {
            let a: Since = parse(args)?;
            let list = stretches(st, a.since_ms, now)?;
            let apps = dp_widgets::screen::per_app(&to_rows(&list), a.since_ms, now);
            let v: Vec<Value> = apps
                .into_iter()
                .map(|(app_id, name, category, ms)| serde_json::json!({ "app_id": app_id, "name": name, "category": category, "ms": ms }))
                .collect();
            Ok(Outcome::reply(Value::Array(v)))
        }
        "screentime.clear" => {
            st.focus = None;
            usage::clear(&st.store.db)?;
            Ok(Outcome::reply(ok()))
        }
        _ => Err(Error::UnknownMethod(method.into())),
    }
}

/// Core rows -> the widget crate's.
pub(crate) fn to_rows(list: &[Usage]) -> Vec<dp_widgets::screen::Use> {
    list.iter()
        .map(|u| dp_widgets::screen::Use {
            app_id: u.app_id.clone(),
            name: u.name.clone(),
            category: u.category.clone(),
            start_ms: u.start_ms,
            end_ms: u.end_ms,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::dispatch as call;
    use serde_json::json;

    fn focus(st: &mut State, app: &str, cats: &str, now: i64) {
        call(
            st,
            "screentime.focus",
            json!({ "app_id": app, "name": app, "categories": cats }),
            now,
        )
        .unwrap();
    }

    #[test]
    fn stretches_are_kept_and_summed() {
        let mut st = State::for_test();
        focus(&mut st, "code", "Development;IDE;", 0);
        focus(&mut st, "code", "Development;IDE;", 30_000); // same app: no new stretch
        focus(&mut st, "firefox", "Network;WebBrowser;", 60_000);
        focus(&mut st, "files", "", 70_000); // under MIN_MS: dropped on close
        focus(&mut st, "", "", 71_000); // idle
        focus(&mut st, "code", "Development;", 100_000);
        let apps = call(
            &mut st,
            "screentime.apps",
            json!({ "since_ms": 0 }),
            130_000,
        )
        .unwrap()
        .reply;
        assert_eq!(
            apps[0],
            json!({ "app_id": "code", "name": "code", "category": "dev", "ms": 90_000 })
        );
        assert_eq!(apps[1]["category"], "web");
        assert_eq!(apps.as_array().unwrap().len(), 2);
        call(&mut st, "screentime.clear", json!({}), 131_000).unwrap();
        let apps = call(
            &mut st,
            "screentime.apps",
            json!({ "since_ms": 0 }),
            132_000,
        )
        .unwrap()
        .reply;
        assert_eq!(apps, json!([]));
    }

    #[test]
    fn off_records_nothing() {
        let mut st = State::for_test();
        st.settings.widgets.screen_time = false;
        focus(&mut st, "code", "Development;", 0);
        assert!(st.focus.is_none());
    }
}
