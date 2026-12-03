//! Menu Bar page: which top-bar items show and in what order (GNOME); on COSMIC each item is a panel applet.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::settings_catalog::{here, menubar_items, shell, Entry};
use crate::settings_core::Ctx;
use crate::settings_rows::{group, note, Page, Reload};

pub fn page(ctx: &Ctx) -> Page {
    let widget = adw::PreferencesPage::new();
    let items: Vec<Entry> = menubar_items().into_iter().filter(here).collect();

    if shell() == "cosmic" {
        let g = group("On COSMIC", "");
        g.add(&note(
            "Each item is a panel applet. Add or move them in COSMIC Settings › Desktop › Panel › Applets \
             (look for “DockPlus”).",
        ));
        let list = group("Applets", "");
        for e in &items {
            list.add(
                &adw::ActionRow::builder()
                    .title(&e.name)
                    .subtitle(&e.bar)
                    .build(),
            );
        }
        widget.add(&g);
        widget.add(&list);
        return Page {
            key: "menubar",
            title: "Menu Bar",
            icon: "view-continuous-symbolic",
            widget,
            reload: Rc::new(|| {}),
        };
    }

    let shown_group = group("Items", "Shown items appear in the top bar in this order.");
    widget.add(&shown_group);
    let rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::default();
    let order: Rc<RefCell<Vec<String>>> = Rc::default();

    // Rebuilt on every change: shown items in order (with up / down), then the rest in catalog order.
    let draw: Rc<RefCell<Option<Reload>>> = Rc::default();
    let send = {
        let (ctx, order, draw) = (ctx.clone(), order.clone(), draw.clone());
        Rc::new(move |next: Vec<String>| {
            *order.borrow_mut() = next.clone();
            // Redraw after the click that caused it has finished (its row is about to be replaced).
            if let Some(d) = draw.borrow().clone() {
                gtk::glib::idle_add_local_once(move || d());
            }
            ctx.write(
                move |cl| async move { cl.menubar_set_items(next).await },
                |_| {},
            );
        })
    };
    let d: Rc<dyn Fn()> = {
        let (g, rows, order, items) = (
            shown_group.clone(),
            rows.clone(),
            order.clone(),
            items.clone(),
        );
        Rc::new(move || {
            for r in rows.borrow_mut().drain(..) {
                g.remove(&r);
            }
            let cur = order.borrow().clone();
            let mut list: Vec<&Entry> = cur
                .iter()
                .filter_map(|id| items.iter().find(|e| &e.id == id))
                .collect();
            list.extend(items.iter().filter(|e| !cur.contains(&e.id)));
            for e in list {
                let row = adw::ActionRow::builder()
                    .title(&e.name)
                    .subtitle(&e.bar)
                    .build();
                let pos = cur.iter().position(|x| *x == e.id);
                if let Some(i) = pos {
                    for (icon, tip, delta) in [
                        ("go-up-symbolic", "Move up", -1i32),
                        ("go-down-symbolic", "Move down", 1),
                    ] {
                        let j = i as i32 + delta;
                        let b = gtk::Button::builder()
                            .icon_name(icon)
                            .tooltip_text(tip)
                            .valign(gtk::Align::Center)
                            .build();
                        b.add_css_class("flat");
                        b.set_sensitive(j >= 0 && (j as usize) < cur.len());
                        let (send, cur) = (send.clone(), cur.clone());
                        b.connect_clicked(move |_| {
                            let mut next = cur.clone();
                            next.swap(i, j as usize);
                            send(next);
                        });
                        row.add_suffix(&b);
                    }
                }
                let sw = gtk::Switch::builder()
                    .active(pos.is_some())
                    .valign(gtk::Align::Center)
                    .build();
                let (send, cur, id) = (send.clone(), cur.clone(), e.id.clone());
                sw.connect_active_notify(move |s| {
                    let mut next: Vec<String> = cur.iter().filter(|x| **x != id).cloned().collect();
                    if s.is_active() {
                        next.push(id.clone());
                    }
                    send(next);
                });
                row.add_suffix(&sw);
                row.set_activatable_widget(Some(&sw));
                g.add(&row);
                rows.borrow_mut().push(row);
            }
        })
    };
    *draw.borrow_mut() = Some(d.clone());

    let reload: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            let (order, d) = (order.clone(), d.clone());
            ctx.call(
                |cl| async move { cl.menubar_items().await },
                move |list: Vec<String>| {
                    *order.borrow_mut() = list;
                    d();
                },
            );
        })
    };
    Page {
        key: "menubar",
        title: "Menu Bar",
        icon: "view-continuous-symbolic",
        widget,
        reload,
    }
}
