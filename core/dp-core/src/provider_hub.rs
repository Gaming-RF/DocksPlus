//! Provider hub: samples watched providers on their catalog interval and emits provider.<id>; idle when unwatched.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dp_providers::Provider;
use serde_json::Value;

use crate::core::Shared;
use crate::error::Error;

/// First reading of a delta provider (CPU) has no sample yet: try again this soon.
const PRIME_RETRY: Duration = Duration::from_millis(500);

struct Entry {
    /// None while the hub thread is sampling it outside the lock.
    provider: Option<Box<dyn Provider>>,
    interval: Duration,
    watchers: BTreeSet<String>,
    next_at: Option<Instant>,
    last: Option<(Instant, Value)>,
    /// Re-send `last` to a new watcher (or sample now if it is stale).
    replay: bool,
    /// Unwatched while out sampling: reset when it comes back.
    reset: bool,
    primed: bool,
}

pub(crate) struct Hub {
    entries: BTreeMap<&'static str, Entry>,
}

impl Hub {
    pub fn new() -> Self {
        let entries = dp_providers::IMPLEMENTED
            .iter()
            .filter_map(|id| {
                let e = Entry {
                    provider: Some(dp_providers::build(id)?),
                    interval: dp_providers::interval(id)?,
                    watchers: BTreeSet::new(),
                    next_at: None,
                    last: None,
                    replay: false,
                    reset: false,
                    primed: false,
                };
                Some((*id, e))
            })
            .collect();
        Hub { entries }
    }

    /// Returns true when the hub thread must wake (new work).
    pub fn watch(&mut self, provider: &str, surface: &str, on: bool) -> Result<bool, Error> {
        let e = self
            .entries
            .get_mut(provider)
            .ok_or_else(|| Error::NotFound(format!("provider {provider}")))?;
        if on {
            let first = e.watchers.is_empty();
            e.watchers.insert(surface.to_string());
            if first {
                e.next_at = Some(Instant::now());
            } else {
                e.replay = true;
            }
            Ok(true)
        } else {
            if e.watchers.remove(surface) && e.watchers.is_empty() {
                stop(e);
            }
            Ok(false)
        }
    }

    /// Latest sample of a watched provider (None when nobody watches it).
    pub fn last(&self, id: &str) -> Option<&Value> {
        let e = self.entries.get(id)?;
        (!e.watchers.is_empty()).then_some(e.last.as_ref().map(|(_, v)| v))?
    }

    /// A surface went off screen: it stops watching everything.
    pub fn drop_surface(&mut self, surface: &str) {
        for e in self.entries.values_mut() {
            if e.watchers.remove(surface) && e.watchers.is_empty() {
                stop(e);
            }
        }
    }
}

fn stop(e: &mut Entry) {
    e.next_at = None;
    e.last = None;
    e.replay = false;
    e.primed = false;
    match e.provider.as_mut() {
        Some(p) => p.reset(),
        None => e.reset = true,
    }
}

fn topic(id: &str) -> String {
    format!("provider.{id}")
}

pub(crate) fn run(shared: Arc<Shared>) {
    let mut g = shared.state.lock().unwrap();
    while !shared.stop.load(Ordering::SeqCst) {
        let now = Instant::now();
        let mut events: Vec<(String, Value)> = vec![];
        let mut due: Vec<(&'static str, Box<dyn Provider>)> = vec![];
        for (id, e) in g.hub.entries.iter_mut() {
            if e.watchers.is_empty() {
                continue;
            }
            if std::mem::take(&mut e.replay) {
                match &e.last {
                    Some((t, v)) if now.duration_since(*t) < e.interval => {
                        events.push((topic(id), v.clone()))
                    }
                    _ => e.next_at = Some(now),
                }
            }
            if e.next_at.is_some_and(|t| t <= now) {
                if let Some(p) = e.provider.take() {
                    due.push((id, p));
                }
            }
        }
        if due.is_empty() && events.is_empty() {
            let next = g
                .hub
                .entries
                .values()
                .filter(|e| !e.watchers.is_empty())
                .filter_map(|e| e.next_at)
                .min();
            g = match next {
                Some(t) => {
                    shared
                        .hub_wake
                        .wait_timeout(g, t.saturating_duration_since(now))
                        .unwrap()
                        .0
                }
                None => shared.hub_wake.wait(g).unwrap(),
            };
            continue;
        }
        drop(g);
        let sampled: Vec<_> = due
            .into_iter()
            .map(|(id, mut p)| {
                let v = p.sample();
                (id, p, v)
            })
            .collect();
        g = shared.state.lock().unwrap();
        for (id, mut p, v) in sampled {
            let e = g.hub.entries.get_mut(id).expect("hub entry");
            if std::mem::take(&mut e.reset) || e.watchers.is_empty() {
                p.reset();
                e.provider = Some(p);
                continue;
            }
            e.provider = Some(p);
            match v {
                Some(v) => {
                    e.last = Some((now, v.clone()));
                    e.next_at = Some(now + e.interval);
                    e.primed = true;
                    events.push((topic(id), v));
                }
                None if !e.primed => {
                    e.primed = true;
                    e.next_at = Some(now + PRIME_RETRY);
                }
                None => e.next_at = Some(now + e.interval),
            }
        }
        drop(g);
        let touched = events.iter().any(|(t, _)| crate::activities::touches(t));
        for (t, v) in events {
            shared.bus.emit(&t, v);
        }
        if touched {
            crate::activities::refresh(&shared);
        }
        g = shared.state.lock().unwrap();
    }
}
