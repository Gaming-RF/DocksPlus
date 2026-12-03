//! Widget jobs: asks the platform to run git / http / gh / shell jobs off the core thread and caches what comes back.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{parse, Outcome};
use crate::core::State;
use crate::error::Error;

/// A job for the platform runner (see dp_widgets::jobs).
#[derive(Debug, Clone, PartialEq)]
pub struct JobSpec {
    pub key: String,
    pub kind: String,
    pub arg: String,
}

/// Platform job runner: runs the job and later calls `Core::set_job(key, result)`.
pub type JobRun = Arc<dyn Fn(JobSpec) + Send + Sync>;

/// A job not answered after this is asked again.
const STALE_ASK_MS: i64 = 60_000;
const MAX_JOBS: usize = 64;

#[derive(Debug, Clone, Default)]
pub struct JobEntry {
    pub asked_ms: Option<i64>,
    pub done_ms: Option<i64>,
    pub result: Option<Value>,
}

/// Starts the job when its result is older than the ttl (and it is not already out); returns what is cached.
pub(crate) fn want(st: &mut State, kind: &str, arg: &str, ttl_s: i64, now: i64) -> Option<Value> {
    let key = dp_widgets::jobs::key(kind, arg);
    let e = st.jobs.entry(key.clone()).or_default();
    let fresh = e.done_ms.is_some_and(|d| now - d < ttl_s * 1000);
    let out = e
        .asked_ms
        .is_some_and(|a| a > e.done_ms.unwrap_or(i64::MIN) && now - a < STALE_ASK_MS);
    if !fresh && !out {
        if let Some(run) = st.job_run.clone() {
            e.asked_ms = Some(now);
            run(JobSpec {
                key,
                kind: kind.into(),
                arg: arg.into(),
            });
        }
    }
    let cached = e.result.clone();
    trim(&mut st.jobs);
    cached
}

/// Keeps the cache bounded: the least recently asked go first.
fn trim(jobs: &mut BTreeMap<String, JobEntry>) {
    while jobs.len() > MAX_JOBS {
        let Some(oldest) = jobs
            .iter()
            .min_by_key(|(_, e)| e.asked_ms)
            .map(|(k, _)| k.clone())
        else {
            return;
        };
        jobs.remove(&oldest);
    }
}

/// The runner's answer.
pub(crate) fn done(st: &mut State, key: &str, result: Value, now: i64) {
    let e = st.jobs.entry(key.to_string()).or_default();
    e.done_ms = Some(now);
    e.result = Some(result);
}

#[derive(Deserialize)]
struct Run {
    id: String,
    index: u32,
}

/// widgets.run_command: runs the instance's n-th command (only commands the user put in its options).
pub(crate) fn run_command(st: &mut State, args: Value, now: i64) -> Result<Outcome, Error> {
    let a: Run = parse(args)?;
    let w = st
        .settings
        .widgets
        .instances
        .iter()
        .find(|w| w.id == a.id && w.widget == "commands")
        .ok_or_else(|| Error::NotFound(format!("commands widget {}", a.id)))?;
    let opts: Vec<(String, String)> = w
        .options
        .iter()
        .map(|o| (o.key.clone(), o.value.clone()))
        .collect();
    let cmd = dp_widgets::jobs::commands(&opts)
        .into_iter()
        .nth(a.index as usize)
        .ok_or_else(|| Error::BadArgs(format!("no command {}", a.index)))?;
    let run = st
        .job_run
        .clone()
        .ok_or_else(|| Error::BadArgs("commands cannot run here".into()))?;
    let key = dp_widgets::jobs::key("shell", &cmd);
    let e = st.jobs.entry(key.clone()).or_default();
    e.asked_ms = Some(now);
    e.result = Some(json!({ "running": true }));
    run(JobSpec {
        key,
        kind: "shell".into(),
        arg: cmd,
    });
    Ok(Outcome::with(
        crate::api::ok(),
        vec![("widgets.data", json!({ "key": "shell" }))],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn asks_once_until_answered_or_stale() {
        let mut st = State::for_test();
        let asked = Arc::new(Mutex::new(vec![]));
        let a = asked.clone();
        st.job_run = Some(Arc::new(move |j: JobSpec| a.lock().unwrap().push(j.key)));
        assert_eq!(want(&mut st, "git", "/r", 30, 0), None);
        want(&mut st, "git", "/r", 30, 1_000); // still out: not asked again
        done(&mut st, "git:/r", json!({ "branch": "main" }), 2_000);
        assert_eq!(
            want(&mut st, "git", "/r", 30, 3_000).unwrap()["branch"],
            "main"
        );
        assert_eq!(asked.lock().unwrap().len(), 1);
        want(&mut st, "git", "/r", 30, 40_000); // ttl passed: asked again, old result still shown
        assert_eq!(asked.lock().unwrap().len(), 2);
    }
}
