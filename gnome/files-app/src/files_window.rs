//! Files window: sidebar (Favorites, Tools), header (back/forward/up, path, search), list, status; folder loading + sizes.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use adw::prelude::*;
use dp_files::ops::Files;
use dp_files::sizes::SizeCache;
use gtk::{gio, glib};

use crate::files_columns::{self, entry, row};
use crate::{files_actions, files_search, files_sidebar};

pub struct Win {
    pub window: adw::ApplicationWindow,
    pub store: gio::ListStore,
    pub sel: gtk::MultiSelection,
    pub view: gtk::ColumnView,
    pub cwd: RefCell<PathBuf>,
    pub back: RefCell<Vec<PathBuf>>,
    pub forward: RefCell<Vec<PathBuf>>,
    pub show_hidden: Cell<bool>,
    pub title: adw::WindowTitle,
    pub status: gtk::Label,
    pub toasts: adw::ToastOverlay,
    pub search: gtk::SearchEntry,
    /// Copied / cut paths (cut = true) for Paste.
    pub clip: RefCell<Option<(Vec<PathBuf>, bool)>>,
    pub files: Arc<Mutex<Files>>,
    pub sizes: Arc<Mutex<SizeCache>>,
    /// Set to stop the current folder's background work (sizes) when leaving it.
    pub stop: RefCell<Arc<AtomicBool>>,
    pub index: files_search::Shared,
    monitor: RefCell<Option<gio::FileMonitor>>,
    reload_pending: Cell<bool>,
}

fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| dp_files::places::home().join(".local/state"))
        .join("dockplus")
}

pub fn open(app: &adw::Application, path: PathBuf) -> Rc<Win> {
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let (view, sel) = files_columns::view(&store);
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .default_width(1000)
        .default_height(640)
        .build();
    let title = adw::WindowTitle::new("Files", "");
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search everywhere"));
    let status = gtk::Label::new(None);
    status.set_xalign(0.0);
    status.add_css_class("dim-label");
    status.set_margin_start(12);
    status.set_margin_bottom(6);
    let win = Rc::new(Win {
        window,
        store,
        sel,
        view,
        cwd: RefCell::new(path.clone()),
        back: RefCell::new(vec![]),
        forward: RefCell::new(vec![]),
        show_hidden: Cell::new(false),
        title,
        status,
        toasts: adw::ToastOverlay::new(),
        search,
        clip: RefCell::new(None),
        files: Arc::new(Mutex::new(Files::new(
            dp_files::trash::home_trash(),
            Some(state_dir().join("files-undo.json")),
        ))),
        sizes: Arc::new(Mutex::new(SizeCache::new(Duration::from_secs(600)))),
        stop: RefCell::new(Arc::new(AtomicBool::new(false))),
        index: files_search::Shared::default(),
        monitor: RefCell::new(None),
        reload_pending: Cell::new(false),
    });
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&win.title));
    for (icon, action, tip) in [
        ("go-previous-symbolic", "back", "Back"),
        ("go-next-symbolic", "forward", "Forward"),
        ("go-up-symbolic", "go-up", "Enclosing Folder"),
    ] {
        let b = gtk::Button::from_icon_name(icon);
        b.set_action_name(Some(&format!("win.{action}")));
        b.set_tooltip_text(Some(tip));
        b.update_property(&[gtk::accessible::Property::Label(tip)]);
        header.pack_start(&b);
    }
    header.pack_end(&win.search);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_child(Some(&win.view));
    scroller.set_vexpand(true);
    crate::files_trace::scroll_test(&scroller, &win.window);
    let main = gtk::Box::new(gtk::Orientation::Vertical, 0);
    main.append(&scroller);
    main.append(&win.status);
    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_start_child(Some(&files_sidebar::sidebar(&win)));
    paned.set_end_child(Some(&main));
    paned.set_shrink_start_child(false);
    win.toasts.set_child(Some(&paned));
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&header);
    tv.set_content(Some(&win.toasts));
    win.window.set_content(Some(&tv));
    let w = win.clone();
    win.view.connect_activate(move |_, pos| {
        if let Some(o) = w.sel.item(pos) {
            let e = entry(&o).clone();
            files_actions::open_entry(&w, &e);
        }
    });
    files_actions::install(&win);
    files_search::install(&win);
    win.load(&path);
    win.window.present();
    win
}

impl Win {
    /// Navigate (history kept).
    pub fn go(self: &Rc<Self>, path: PathBuf) {
        let cur = self.cwd.replace(path.clone());
        if cur != path {
            self.back.borrow_mut().push(cur);
            self.forward.borrow_mut().clear();
        }
        self.load(&path);
    }

    pub fn reload(self: &Rc<Self>) {
        let p = self.cwd.borrow().clone();
        self.load(&p);
    }

    /// Replaces the list with `entries` (folder, search results or a tool's list) and starts folder sizes.
    pub fn show(self: &Rc<Self>, entries: Vec<dp_files::Entry>, status: String) {
        self.stop.borrow().store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.stop.replace(stop.clone());
        let dirs: Vec<PathBuf> = entries
            .iter()
            .filter(|e| e.is_dir && !e.is_link)
            .map(|e| e.path.clone())
            .collect();
        let rows: Vec<glib::BoxedAnyObject> = entries.into_iter().map(row).collect();
        self.store.splice(0, self.store.n_items(), &rows);
        self.status.set_text(&status);
        let pos: HashMap<PathBuf, u32> = (0..self.store.n_items())
            .filter_map(|i| Some((entry(&self.store.item(i)?).path.clone(), i)))
            .collect();
        let (w, sizes) = (self.clone(), self.sizes.clone());
        glib::spawn_future_local(async move {
            for d in dirs {
                let (s, st, dd) = (sizes.clone(), stop.clone(), d.clone());
                let got = gio::spawn_blocking(move || s.lock().ok()?.size(&dd, &st))
                    .await
                    .ok()
                    .flatten();
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if let (Some(n), Some(&i)) = (got, pos.get(&d)) {
                    if let Some(obj) = w.store.item(i).and_downcast::<glib::BoxedAnyObject>() {
                        obj.borrow_mut::<dp_files::Entry>().bytes = n.max(1);
                        w.store.items_changed(i, 1, 1);
                    }
                }
            }
        });
    }

    pub fn load(self: &Rc<Self>, path: &Path) {
        let t = std::time::Instant::now();
        let r = dp_files::list(path, self.show_hidden.get());
        if std::env::var_os("DOCKPLUS_FILES_TRACE").is_some() {
            let n = r.as_ref().map_or(0, Vec::len);
            glib::idle_add_local_once(move || {
                eprintln!(
                    "dockplus-files: {n} items shown in {} ms",
                    t.elapsed().as_millis()
                )
            });
        }
        match r {
            Ok(entries) => {
                let free = free_space(path);
                let n = entries.len();
                self.title.set_title(
                    &path
                        .file_name()
                        .map_or("/".into(), |n| n.to_string_lossy().into_owned()),
                );
                self.title.set_subtitle(&path.display().to_string());
                self.show(
                    entries,
                    format!("{n} item{}{free}", if n == 1 { "" } else { "s" }),
                );
                self.watch(path);
            }
            Err(e) => self.toast(&format!("Cannot open {}: {e}", path.display())),
        }
    }

    /// Reload (debounced) when the folder changes on disk; sizes above the change go stale.
    fn watch(self: &Rc<Self>, path: &Path) {
        let m = gio::File::for_path(path)
            .monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
            .ok();
        if let Some(m) = &m {
            let w = Rc::downgrade(self);
            m.connect_changed(move |_, f, _, _| {
                let Some(w) = w.upgrade() else { return };
                if let (Some(p), Ok(mut s)) = (f.path(), w.sizes.lock()) {
                    s.invalidate(&p);
                }
                if w.reload_pending.replace(true) {
                    return;
                }
                let w2 = w.clone();
                glib::timeout_add_local_once(Duration::from_millis(300), move || {
                    w2.reload_pending.set(false);
                    if w2.search.text().is_empty() {
                        w2.reload();
                    }
                });
            });
        }
        self.monitor.replace(m);
    }

    pub fn toast(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::new(text));
    }
}

fn free_space(path: &Path) -> String {
    gio::File::for_path(path)
        .query_filesystem_info("filesystem::free", gio::Cancellable::NONE)
        .ok()
        .map(|i| {
            format!(
                ", {} free",
                dp_files::human_bytes(i.attribute_uint64("filesystem::free"))
            )
        })
        .unwrap_or_default()
}
