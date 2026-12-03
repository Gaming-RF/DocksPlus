//! Dock page tiles: the dock's items in order (move, remove) and adding an app, widget, folder or separator.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use dp_client::DockItem;
use gtk::gio;
use serde::Deserialize;

use crate::settings_core::Ctx;
use crate::settings_rows::{button_row, group};

#[derive(Deserialize)]
struct Widget {
    id: String,
    name: String,
    #[serde(default)]
    surfaces: Vec<String>,
    #[serde(default)]
    os: Vec<String>,
}
#[derive(Deserialize)]
struct Widgets {
    widget: Vec<Widget>,
}

/// Widgets that can be dock tiles here (catalog/widgets.toml, surface "dock", not macOS-only).
fn dock_widgets() -> Vec<(String, String)> {
    let w: Widgets =
        toml::from_str(include_str!("../../../catalog/widgets.toml")).expect("widgets.toml");
    w.widget
        .into_iter()
        .filter(|w| {
            w.surfaces.iter().any(|s| s == "dock")
                && (w.os.is_empty() || w.os.iter().any(|o| o == "linux"))
        })
        .map(|w| (w.id, w.name))
        .collect()
}

/// Installed apps a launcher would show: (desktop id, name), by name.
fn apps() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = gio::AppInfo::all()
        .into_iter()
        .filter(|a| a.should_show())
        .filter_map(|a| Some((a.id()?.to_string(), a.display_name().to_string())))
        .collect();
    v.sort_by_key(|a| a.1.to_lowercase());
    v
}

fn describe(it: &DockItem, widgets: &[(String, String)]) -> (String, &'static str) {
    match it.kind.as_str() {
        "app" => (
            gio::DesktopAppInfo::new(&it.id)
                .map_or(it.id.trim_end_matches(".desktop").to_string(), |a| {
                    a.display_name().to_string()
                }),
            "App",
        ),
        "widget" => (
            widgets
                .iter()
                .find(|w| w.0 == it.id)
                .map_or(it.id.clone(), |w| w.1.clone()),
            "Widget",
        ),
        "folder" if it.id == "downloads" => ("Downloads".into(), "Folder"),
        "folder" => (
            it.id.rsplit('/').next().unwrap_or(&it.id).to_string(),
            "Folder",
        ),
        _ => ("Separator".into(), ""),
    }
}

pub struct Tiles {
    ctx: Ctx,
    list: adw::PreferencesGroup,
    rows: RefCell<Vec<gtk::Widget>>,
    items: RefCell<Vec<DockItem>>,
    widgets: Vec<(String, String)>,
}

impl Tiles {
    pub fn new(ctx: &Ctx, page: &adw::PreferencesPage) -> Rc<Self> {
        let list = group("Tiles", "Apps, widgets and folders on the dock, in order.");
        page.add(&list);
        let me = Rc::new(Tiles {
            ctx: ctx.clone(),
            list,
            rows: RefCell::default(),
            items: RefCell::default(),
            widgets: dock_widgets(),
        });
        me.add_rows(page);
        me
    }

    fn add_rows(self: &Rc<Self>, page: &adw::PreferencesPage) {
        let g = group("Add to the dock", "");
        page.add(&g);
        let apps = apps();
        let names: Vec<&str> = apps.iter().map(|a| a.1.as_str()).collect();
        let app = adw::ComboRow::builder()
            .title("App")
            .model(&gtk::StringList::new(&names))
            .enable_search(true)
            .build();
        let wnames: Vec<&str> = self.widgets.iter().map(|w| w.1.as_str()).collect();
        let widget = adw::ComboRow::builder()
            .title("Widget")
            .model(&gtk::StringList::new(&wnames))
            .build();
        let (row, add) = button_row("Add the app and widget above", "Each button adds one", "");
        let add_app = gtk::Button::builder()
            .label("Add App")
            .valign(gtk::Align::Center)
            .build();
        let add_widget = gtk::Button::builder()
            .label("Add Widget")
            .valign(gtk::Align::Center)
            .build();
        row.remove(&add);
        row.add_suffix(&add_app);
        row.add_suffix(&add_widget);
        let (frow, add_folder) = button_row("Folder", "A stack of its newest files", "Choose…");
        let (srow, add_sep) = button_row("Separator", "A thin line between groups", "Add");
        for r in [
            app.upcast_ref::<gtk::Widget>(),
            widget.upcast_ref(),
            row.upcast_ref(),
            frow.upcast_ref(),
            srow.upcast_ref(),
        ] {
            g.add(r);
        }
        let me = self.clone();
        add_app.connect_clicked(move |_| {
            if let Some(a) = apps.get(app.selected() as usize) {
                me.push(DockItem {
                    kind: "app".into(),
                    id: a.0.clone(),
                });
            }
        });
        let me = self.clone();
        add_widget.connect_clicked(move |_| {
            if let Some(w) = me.widgets.get(widget.selected() as usize) {
                let id = w.0.clone();
                me.push(DockItem {
                    kind: "widget".into(),
                    id,
                });
            }
        });
        let me = self.clone();
        add_folder.connect_clicked(move |_| {
            let me2 = me.clone();
            gtk::FileDialog::builder()
                .title("Choose a folder")
                .build()
                .select_folder(Some(&me.ctx.window), gio::Cancellable::NONE, move |r| {
                    if let Some(p) = r.ok().and_then(|f| f.path()) {
                        me2.push(DockItem {
                            kind: "folder".into(),
                            id: p.to_string_lossy().into_owned(),
                        });
                    }
                });
        });
        let me = self.clone();
        add_sep.connect_clicked(move |_| {
            me.push(DockItem {
                kind: "separator".into(),
                id: String::new(),
            })
        });
    }

    pub fn show(self: &Rc<Self>, items: &[DockItem]) {
        if *self.items.borrow() == items && !self.rows.borrow().is_empty() {
            return;
        }
        *self.items.borrow_mut() = items.to_vec();
        for r in self.rows.borrow_mut().drain(..) {
            self.list.remove(&r);
        }
        let n = items.len();
        for (i, it) in items.iter().enumerate() {
            let (name, kind) = describe(it, &self.widgets);
            let row = adw::ActionRow::builder()
                .title(&name)
                .subtitle(kind)
                .build();
            for (icon, tip, to) in [
                ("go-up-symbolic", "Move up", i.checked_sub(1)),
                (
                    "go-down-symbolic",
                    "Move down",
                    (i + 1 < n).then_some(i + 1),
                ),
            ] {
                let b = gtk::Button::builder()
                    .icon_name(icon)
                    .tooltip_text(tip)
                    .valign(gtk::Align::Center)
                    .build();
                b.add_css_class("flat");
                b.set_sensitive(to.is_some());
                let me = self.clone();
                b.connect_clicked(move |_| {
                    if let Some(j) = to {
                        let mut v = me.items.borrow().clone();
                        v.swap(i, j);
                        me.save(v);
                    }
                });
                row.add_suffix(&b);
            }
            let rm = gtk::Button::builder()
                .icon_name("user-trash-symbolic")
                .tooltip_text("Remove")
                .valign(gtk::Align::Center)
                .build();
            rm.add_css_class("flat");
            let me = self.clone();
            rm.connect_clicked(move |_| {
                let mut v = me.items.borrow().clone();
                v.remove(i);
                me.save(v);
            });
            row.add_suffix(&rm);
            self.list.add(&row);
            self.rows.borrow_mut().push(row.upcast());
        }
    }

    fn push(self: &Rc<Self>, it: DockItem) {
        let mut v = self.items.borrow().clone();
        if it.kind != "separator" && v.contains(&it) {
            self.ctx.toast("Already on the dock");
            return;
        }
        v.push(it);
        self.save(v);
    }

    /// Saves, then draws the core's answer (it drops duplicates and keeps order).
    fn save(self: &Rc<Self>, items: Vec<DockItem>) {
        let me = self.clone();
        self.ctx.write(
            move |cl| async move { cl.dock_set_items(items).await },
            move |st| {
                me.items.borrow_mut().clear(); // force a redraw
                me.show(&st.items);
            },
        );
    }
}
