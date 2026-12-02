//! Timer scheduler thread: sleeps until the next deadline (no polling), then finishes due timers.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use crate::clock::now_ms;
use crate::core::{Shared, State};
use crate::objects::timer::{self, TimerState};

/// Finishes due timers; returns their events and the next deadline among running timers.
pub(crate) fn tick(
    st: &mut State,
    now: i64,
) -> (Vec<(&'static str, serde_json::Value)>, Option<i64>) {
    let timers = match timer::list(&st.store.db) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("dp-scheduler: list timers: {e}");
            return (vec![], None);
        }
    };
    let mut events = vec![];
    let mut next: Option<i64> = None;
    for mut t in timers {
        if t.is_due(now) {
            let owner = st.surfaces.ring_owner(&t.started_by);
            t.finish(owner);
            if let Err(e) = timer::save(&st.store.db, &t) {
                eprintln!("dp-scheduler: save timer {}: {e}", t.id);
                continue;
            }
            let v = serde_json::to_value(&t).unwrap_or_default();
            events.push(("timer.changed", v.clone()));
            events.push(("timer.finished", v));
        } else if t.state == TimerState::Running {
            if let Some(end) = t.ends_at_ms {
                next = Some(next.map_or(end, |n| n.min(end)));
            }
        }
    }
    (events, next)
}

pub(crate) fn run(shared: Arc<Shared>) {
    let mut guard = shared.state.lock().unwrap();
    while !shared.stop.load(Ordering::SeqCst) {
        let now = now_ms();
        let (events, next) = tick(&mut guard, now);
        if !events.is_empty() {
            drop(guard);
            shared.emit_all(events);
            guard = shared.state.lock().unwrap();
            continue;
        }
        guard = match next {
            Some(end) => {
                let wait = Duration::from_millis((end - now).max(1) as u64);
                shared.wake.wait_timeout(guard, wait).unwrap().0
            }
            None => shared.wake.wait(guard).unwrap(),
        };
    }
}
