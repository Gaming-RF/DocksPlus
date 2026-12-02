//! Core handle: owns store + surfaces behind one lock, the event bus and the timer scheduler thread.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::api;
use crate::bus::{Bus, Event, SubscriptionId};
use crate::clock::now_ms;
use crate::error::Error;
use crate::ring::Surfaces;
use crate::scheduler;
use crate::store::Store;

pub(crate) struct State {
    pub store: Store,
    pub surfaces: Surfaces,
    pub seq: u64,
}

impl State {
    /// Short unique id: millis + per-process sequence, base 36-ish hex.
    pub fn new_id(&mut self, prefix: &str, now: i64) -> String {
        self.seq += 1;
        format!(
            "{prefix}{now:x}{:x}{:03x}",
            std::process::id() & 0xfff,
            self.seq & 0xfff
        )
    }
}

pub(crate) struct Shared {
    pub state: Mutex<State>,
    pub bus: Bus,
    pub wake: Condvar,
    pub stop: AtomicBool,
}

impl Shared {
    pub fn emit_all(&self, events: Vec<(&'static str, serde_json::Value)>) {
        for (topic, payload) in events {
            self.bus.emit(topic, payload);
        }
    }
}

pub struct Core {
    shared: Arc<Shared>,
    scheduler: Option<JoinHandle<()>>,
}

impl Core {
    pub fn open(path: &Path) -> Result<Self, Error> {
        Ok(Self::with_store(Store::open(path)?))
    }

    pub fn in_memory() -> Result<Self, Error> {
        Ok(Self::with_store(Store::in_memory()?))
    }

    fn with_store(store: Store) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                store,
                surfaces: Surfaces::default(),
                seq: 0,
            }),
            bus: Bus::default(),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
        });
        let s = shared.clone();
        let handle = std::thread::Builder::new()
            .name("dp-scheduler".into())
            .spawn(move || scheduler::run(s))
            .expect("spawn scheduler");
        Core {
            shared,
            scheduler: Some(handle),
        }
    }

    /// Run one API method (see api/dockplus.api.toml) with JSON args; returns JSON.
    pub fn call(&self, method: &str, args_json: &str) -> Result<String, Error> {
        let args: serde_json::Value = if args_json.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(args_json)?
        };
        let outcome = {
            let mut st = self.shared.state.lock().unwrap();
            api::dispatch(&mut st, method, args, now_ms())?
        };
        if outcome.reschedule {
            self.shared.wake.notify_all();
        }
        self.shared.emit_all(outcome.events);
        Ok(outcome.reply.to_string())
    }

    pub fn subscribe(&self, f: impl Fn(&Event) + Send + Sync + 'static) -> SubscriptionId {
        self.shared.bus.subscribe(f)
    }

    pub fn unsubscribe(&self, id: SubscriptionId) {
        self.shared.bus.unsubscribe(id)
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // Set the flag under the lock: the scheduler holds it from its stop check until it waits,
        // so the notify below cannot slip into that gap and be lost (that hung Drop forever).
        {
            let _guard = self.shared.state.lock().unwrap();
            self.shared.stop.store(true, Ordering::SeqCst);
        }
        self.shared.wake.notify_all();
        if let Some(h) = self.scheduler.take() {
            let _ = h.join();
        }
    }
}
