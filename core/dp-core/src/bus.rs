//! Event bus: fan-out of (topic, JSON payload) events to subscribers (shell bridges).

use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub topic: String,
    pub payload: serde_json::Value,
}

pub type SubscriptionId = u64;
type Listener = Arc<dyn Fn(&Event) + Send + Sync>;

#[derive(Default)]
pub struct Bus {
    inner: Mutex<(SubscriptionId, Vec<(SubscriptionId, Listener)>)>,
}

impl Bus {
    pub fn subscribe(&self, f: impl Fn(&Event) + Send + Sync + 'static) -> SubscriptionId {
        let mut g = self.inner.lock().unwrap();
        g.0 += 1;
        let id = g.0;
        g.1.push((id, Arc::new(f)));
        id
    }

    pub fn unsubscribe(&self, id: SubscriptionId) {
        self.inner.lock().unwrap().1.retain(|(i, _)| *i != id);
    }

    /// Calls listeners outside the lock so a listener may subscribe or call back into the core.
    pub fn emit(&self, topic: &str, payload: serde_json::Value) {
        let listeners: Vec<Listener> = self
            .inner
            .lock()
            .unwrap()
            .1
            .iter()
            .map(|(_, l)| l.clone())
            .collect();
        let ev = Event {
            topic: topic.to_string(),
            payload,
        };
        for l in listeners {
            l(&ev);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn emit_reaches_subscribers_until_unsubscribed() {
        let bus = Bus::default();
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        let id = bus.subscribe(move |_| {
            h.fetch_add(1, Ordering::SeqCst);
        });
        bus.emit("a", serde_json::json!({}));
        bus.unsubscribe(id);
        bus.emit("a", serde_json::json!({}));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }
}
