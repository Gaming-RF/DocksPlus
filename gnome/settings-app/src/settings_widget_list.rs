//! Widgets page lists: every placed widget (size, options, remove) and a gallery to add one to the desktop.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use adw::prelude::*;
use dp_client::{Note, WidgetDef, WidgetInstance, WidgetOption, WidgetOptionDef, WidgetsState};

use crate::settings_core::Ctx;
use crate::settings_rows::{button_row, group};

/// Shown for every widget, before its own options.
fn label_option() -> WidgetOptionDef {
    WidgetOptionDef {
        key: "label".into(),
        label: "Title".into(),
        hint: "Empty = the widget's name".into(),
        kind: "text".into(),
    }
}

pub struct Lists {
    ctx: Ctx,
    placed: adw::PreferencesGroup,
    rows: RefCell<Vec<adw::ExpanderRow>>,
    open: RefCell<BTreeSet<String>>,
    shown: RefCell<String>,
    pub gallery: RefCell<Vec<WidgetDef>>,
    pub notes: RefCell<Vec<Note>>,
    count: RefCell<usize>,
}

impl Lists {
    pub fn new(ctx: &Ctx, page: &adw::PreferencesPage) -> Rc<Self> {
        let placed = group(
            "On the desktop",
            "Expand a widget to change its size and options.",
        );
        page.add(&placed);
        let me = Rc::new(Lists {
            ctx: ctx.clone(),
            placed,
            rows: RefCell::default(),
            open: RefCell::default(),
            shown: RefCell::default(),
            gallery: RefCell::default(),
            notes: RefCell::default(),
            count: RefCell::new(0),
        });
        me.add_group(page);
        me
    }

    /// Gallery: pick a widget and a size, then place it near the top-left of the first monitor.
    fn add_group(self: &Rc<Self>, page: &adw::PreferencesPage) {
        let g = group("Add a widget", "");
        page.add(&g);
        let pick = adw::ComboRow::builder().title("Widget").build();
        let size = adw::ComboRow::builder().title("Size").build();
        let (row, add) = button_row("Put on the desktop", "Drag it into place there", "Add");
        g.add(&pick);
        g.add(&size);
        g.add(&row);
        let me = self.clone();
        let fill_sizes = {
            let (me, size) = (me.clone(), size.clone());
            move |i: u32| {
                let sizes = me
                    .gallery
                    .borrow()
                    .get(i as usize)
                    .map(|d| d.sizes.clone())
                    .unwrap_or_default();
                let names: Vec<&str> = sizes.iter().map(String::as_str).collect();
                size.set_model(Some(&gtk::StringList::new(&names)));
            }
        };
        let fs = fill_sizes.clone();
        pick.connect_selected_notify(move |p| fs(p.selected()));
        // The gallery arrives later: fill the picker when the page reloads.
        let (p2, m2) = (pick.clone(), me.clone());
        self.ctx.call(
            |cl| async move { cl.widgets_gallery().await },
            move |defs| {
                let names: Vec<String> = defs
                    .iter()
                    .map(|d| format!("{} · {}", d.name, d.group))
                    .collect();
                let refs: Vec<&str> = names.iter().map(String::as_str).collect();
                *m2.gallery.borrow_mut() = defs;
                p2.set_model(Some(&gtk::StringList::new(&refs)));
                fill_sizes(p2.selected());
                m2.rebuild_force();
            },
        );
        add.connect_clicked(move |_| {
            let Some(def) = me.gallery.borrow().get(pick.selected() as usize).cloned() else {
                return;
            };
            let s = def
                .sizes
                .get(size.selected() as usize)
                .cloned()
                .unwrap_or_else(|| "S".into());
            let n = *me.count.borrow() as i64;
            let (x, y) = (48 + 36 * (n % 8), 96 + 36 * (n % 8));
            let c = me.ctx.clone();
            me.ctx.call(
                move |cl| async move { cl.widgets_add(&def.id, &s, 0, x, y).await },
                move |_| c.toast("Added: right-click it on the desktop for more"),
            );
        });
    }

    /// Redraws the placed list when instances (other than their place) changed.
    pub fn show(self: &Rc<Self>, st: &WidgetsState) {
        *self.count.borrow_mut() = st.instances.len();
        let key: Vec<_> = st
            .instances
            .iter()
            .map(|w| (&w.id, &w.widget, &w.size, &w.options))
            .collect();
        let key = format!("{key:?}{}", self.gallery.borrow().len());
        if *self.shown.borrow() == key {
            return;
        }
        *self.shown.borrow_mut() = key;
        for r in self.rows.borrow_mut().drain(..) {
            self.placed.remove(&r);
        }
        for w in &st.instances {
            let r = self.instance_row(w);
            self.placed.add(&r);
            self.rows.borrow_mut().push(r);
        }
    }

    fn rebuild_force(self: &Rc<Self>) {
        self.shown.borrow_mut().clear();
        let me = self.clone();
        self.ctx.call(
            |cl| async move { cl.widgets_state().await },
            move |st| me.show(&st),
        );
    }

    fn instance_row(self: &Rc<Self>, w: &WidgetInstance) -> adw::ExpanderRow {
        let def = self
            .gallery
            .borrow()
            .iter()
            .find(|d| d.id == w.widget)
            .cloned();
        let get = |k: &str| {
            w.options
                .iter()
                .find(|o| o.key == k)
                .map(|o| o.value.clone())
                .unwrap_or_default()
        };
        let name = def.as_ref().map_or(w.widget.clone(), |d| d.name.clone());
        let title = Some(get("label")).filter(|l| !l.is_empty()).unwrap_or(name);
        let row = adw::ExpanderRow::builder()
            .title(&title)
            .subtitle(format!("Size {}", w.size))
            .build();
        row.set_expanded(self.open.borrow().contains(&w.id));
        {
            let (me, id) = (self.clone(), w.id.clone());
            row.connect_expanded_notify(move |r| {
                let mut open = me.open.borrow_mut();
                if r.is_expanded() {
                    open.insert(id.clone());
                } else {
                    open.remove(&id);
                }
            });
        }
        if let Some(d) = &def {
            if d.sizes.len() > 1 {
                let names: Vec<&str> = d.sizes.iter().map(String::as_str).collect();
                let size = adw::ComboRow::builder()
                    .title("Size")
                    .model(&gtk::StringList::new(&names))
                    .build();
                size.set_selected(d.sizes.iter().position(|s| *s == w.size).unwrap_or(0) as u32);
                let (me, inst, sizes) = (self.clone(), w.clone(), d.sizes.clone());
                size.connect_selected_notify(move |c| {
                    let mut i = inst.clone();
                    i.size = sizes.get(c.selected() as usize).cloned().unwrap_or(i.size);
                    me.save(i);
                });
                row.add_row(&size);
            }
        }
        let opts =
            std::iter::once(label_option()).chain(def.iter().flat_map(|d| d.options.clone()));
        for o in opts {
            let value = get(&o.key);
            let field = self.option_row(w, &o, &value);
            row.add_row(&field);
        }
        let (rm, b) = button_row("Remove from the desktop", "", "Remove");
        b.add_css_class("destructive-action");
        let (me, id) = (self.clone(), w.id.clone());
        b.connect_clicked(move |_| {
            let id = id.clone();
            me.ctx.write(
                move |cl| async move { cl.widgets_remove(&id).await },
                |_| {},
            );
        });
        row.add_row(&rm);
        row
    }

    /// One option: an entry (Enter or the check button applies), several lines, a folder or a note.
    fn option_row(
        self: &Rc<Self>,
        w: &WidgetInstance,
        o: &WidgetOptionDef,
        value: &str,
    ) -> gtk::Widget {
        let set = {
            let (me, inst, key) = (self.clone(), w.clone(), o.key.clone());
            Rc::new(move |v: String| {
                let mut i = inst.clone();
                i.options.retain(|x| x.key != key);
                if !v.trim().is_empty() {
                    i.options.push(WidgetOption {
                        key: key.clone(),
                        value: v,
                    });
                }
                me.save(i);
            })
        };
        crate::settings_widget_options::option_row(&self.ctx, &self.notes.borrow(), o, value, set)
    }

    fn save(self: &Rc<Self>, i: WidgetInstance) {
        self.ctx
            .write(move |cl| async move { cl.widgets_update(i).await }, |_| {});
    }
}
