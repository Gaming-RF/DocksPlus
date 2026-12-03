//! Files search + tools: a home index built in the background, results as you type; Large Files and Duplicates.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, RwLock};

use adw::prelude::*;
use dp_files::index::Index;
use gtk::{gio, glib};

use crate::files_window::Win;

const RESULTS: usize = 300;
const LARGE: u64 = 100_000_000;

/// The index, once built (shared by every window).
#[derive(Default, Clone)]
pub struct Shared(pub Arc<RwLock<Option<Index>>>);

fn stat_all(paths: impl IntoIterator<Item = PathBuf>) -> Vec<dp_files::Entry> {
    paths
        .into_iter()
        .filter_map(|p| dp_files::stat(&p).ok())
        .collect()
}

pub fn install(w: &Rc<Win>) {
    let shared = w.index.0.clone();
    glib::spawn_future_local(async move {
        let built = gio::spawn_blocking(|| {
            Index::build(&[dp_files::places::home()], &AtomicBool::new(false))
        })
        .await;
        if let (Ok(idx), Ok(mut slot)) = (built, shared.write()) {
            *slot = Some(idx);
        }
    });
    let weak = Rc::downgrade(w);
    w.search.connect_search_changed(move |s| {
        let Some(w) = weak.upgrade() else { return };
        let q = s.text().to_string();
        if q.is_empty() {
            w.reload();
            return;
        }
        let ready = w
            .index
            .0
            .read()
            .ok()
            .and_then(|g| g.as_ref().map(|i| i.search(&q, RESULTS)));
        match ready {
            Some(hits) => {
                let n = hits.len();
                w.show(
                    stat_all(hits.into_iter().map(|h| h.path)),
                    format!("{n} found everywhere"),
                );
            }
            None => {
                // Index still building: this folder only.
                let ql = q.to_lowercase();
                let here: Vec<_> = dp_files::list(&w.cwd.borrow(), w.show_hidden.get())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|e| dp_files::index::score(&e.name.to_lowercase(), &ql).is_some())
                    .collect();
                let n = here.len();
                w.show(here, format!("{n} found in this folder (still indexing)"));
            }
        }
    });
    let weak = Rc::downgrade(w);
    w.search.connect_stop_search(move |s| {
        s.set_text("");
        if let Some(w) = weak.upgrade() {
            w.view.grab_focus();
        }
    });
}

pub fn large_files(w: &Rc<Win>) {
    let root = w.cwd.borrow().clone();
    w.status.set_text("Looking for large files…");
    let w = w.clone();
    glib::spawn_future_local(async move {
        let r = root.clone();
        let found = gio::spawn_blocking(move || {
            dp_files::tools::large_files(&r, LARGE, 500, &AtomicBool::new(false))
        })
        .await
        .unwrap_or_default();
        let total: u64 = found.iter().map(|(_, n)| n).sum();
        let n = found.len();
        w.show(
            stat_all(found.into_iter().map(|(p, _)| p)),
            format!(
                "{n} files over 100 MB in {}, {} in all",
                root.display(),
                dp_files::human_bytes(total)
            ),
        );
    });
}

pub fn duplicates(w: &Rc<Win>) {
    let root = w.cwd.borrow().clone();
    w.status.set_text("Comparing files…");
    let w = w.clone();
    glib::spawn_future_local(async move {
        let r = root.clone();
        let groups = gio::spawn_blocking(move || {
            dp_files::tools::duplicates(&r, 1, &AtomicBool::new(false))
        })
        .await
        .unwrap_or_default();
        let wasted: u64 = groups.iter().map(|(n, g)| n * (g.len() as u64 - 1)).sum();
        let n = groups.len();
        let paths = groups.into_iter().flat_map(|(_, g)| g);
        w.show(
            stat_all(paths),
            format!(
                "{n} sets of identical files, {} could be freed",
                dp_files::human_bytes(wasted)
            ),
        );
    });
}
