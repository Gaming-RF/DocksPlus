//! island.activities has gone out when a call returns, also when the scheduler thread refreshes it; listeners may call back in.

use std::sync::{mpsc, Arc, Mutex, OnceLock, Weak};
use std::thread::sleep;
use std::time::Duration;

use dp_core::Core;

const TIMER: &str = r#"{"label":"Tea","duration_ms":60000,"surface":"t"}"#;

#[test]
fn a_call_returns_after_its_activities_event() {
    let c = Core::in_memory().unwrap();
    sleep(Duration::from_millis(100)); // the scheduler thread is waiting now
    let seen = Arc::new(Mutex::new(0));
    let s = seen.clone();
    c.subscribe(move |e| match e.topic.as_str() {
        // The scheduler, woken by the new timer, gets to refresh the activities first…
        "timer.changed" => sleep(Duration::from_millis(30)),
        // …and is slow to deliver them.
        "island.activities" => {
            sleep(Duration::from_millis(60));
            *s.lock().unwrap() += 1;
        }
        _ => {}
    });
    c.call("timer.start", TIMER).unwrap();
    assert_eq!(*seen.lock().unwrap(), 1);
}

#[test]
fn a_listener_may_change_the_activities() {
    let (done, wait) = mpsc::channel();
    std::thread::spawn(move || {
        let c = Arc::new(Core::in_memory().unwrap());
        let (me, once): (Weak<Core>, OnceLock<()>) = (Arc::downgrade(&c), OnceLock::new());
        c.subscribe(move |e| {
            if e.topic == "island.activities" && once.set(()).is_ok() {
                me.upgrade().unwrap().call("timer.start", TIMER).unwrap();
            }
        });
        c.call("timer.start", TIMER).unwrap();
        done.send(c.call("island.activities", "{}").unwrap())
            .unwrap();
    });
    let list = wait.recv_timeout(Duration::from_secs(10));
    assert_eq!(list.expect("deadlock").matches("\"Tea\"").count(), 2);
}
