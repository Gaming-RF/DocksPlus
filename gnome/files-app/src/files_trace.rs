//! Files scroll test (DOCKPLUS_FILES_SCROLL_TEST=1): scrolls the list top to bottom one step per frame, prints per-frame work (update -> after paint), quits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use adw::prelude::*;
use gtk::glib;

const STEP_PX: f64 = 120.0;

fn report(work: &[f64], px: f64) -> String {
    let mut s = work.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len().max(1);
    let avg = s.iter().sum::<f64>() / n as f64;
    let p95 = s.get(n * 95 / 100).or(s.last()).copied().unwrap_or(0.0);
    let worst = s.last().copied().unwrap_or(0.0);
    let slow = s.iter().filter(|w| **w > 16.7).count();
    format!("dockplus-files scroll: {px:.0} px in {} frames, work avg {avg:.2} ms, p95 {p95:.2} ms, worst {worst:.2} ms, over 16.7 ms: {slow}", s.len())
}

pub fn scroll_test(scroller: &gtk::ScrolledWindow, window: &adw::ApplicationWindow) {
    if std::env::var_os("DOCKPLUS_FILES_SCROLL_TEST").is_none() {
        return;
    }
    let (s, w) = (scroller.clone(), window.clone());
    glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || {
        let start: Rc<Cell<Option<Instant>>> = Rc::default();
        let work: Rc<RefCell<Vec<f64>>> = Rc::default();
        let (st, wk) = (start.clone(), work.clone());
        let Some(clock) = s.frame_clock() else { return };
        clock.connect_after_paint(move |_| {
            if let Some(t) = st.take() {
                wk.borrow_mut().push(t.elapsed().as_secs_f64() * 1000.0);
            }
        });
        s.add_tick_callback(move |sw, _| {
            let adj = sw.vadjustment();
            let end = adj.upper() - adj.page_size();
            if adj.value() >= end - 0.5 {
                eprintln!("{}", report(&work.borrow(), end));
                w.close();
                return glib::ControlFlow::Break;
            }
            start.set(Some(Instant::now()));
            adj.set_value((adj.value() + STEP_PX).min(end));
            glib::ControlFlow::Continue
        });
    });
}
