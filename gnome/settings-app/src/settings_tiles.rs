//! Tiles page: snap areas, saved window layouts (save / restore / delete); GNOME only (COSMIC has no window-moving protocol).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use dp_client::TilesState;

use crate::settings_catalog::shell;
use crate::settings_core::Ctx;
use crate::settings_rows::{group, note, switch, Guard, Page};

pub fn page(ctx: &Ctx) -> Page {
    let widget = adw::PreferencesPage::new();
    let guard = Guard::default();

    let main = group("", "");
    widget.add(&main);
    if shell() == "cosmic" {
        main.add(&note(
            "Tiles is not available on COSMIC yet: COSMIC does not let other apps move windows.",
        ));
        return Page {
            key: "tiles",
            title: "Tiles",
            icon: "view-grid-symbolic",
            widget,
            reload: Rc::new(|| {}),
        };
    }
    main.add(&note(
        "Turn Tiles on under General. Then Ctrl+Alt with an arrow key sends a window to a half; \
         Ctrl+Alt+Enter fills the screen. GNOME's own edge tiling is off while Tiles is on.",
    ));
    let snap = switch(
        "Snap areas",
        "Drag a window to an edge or corner to place it there",
    );
    main.add(&snap);

    let layouts = group(
        "Window layouts",
        "Save where your windows are, and put them back later.",
    );
    let save = adw::EntryRow::builder()
        .title("Save current windows as…")
        .show_apply_button(true)
        .build();
    layouts.add(&save);
    widget.add(&layouts);
    let rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::default();

    {
        let (c, g) = (ctx.clone(), guard.clone());
        snap.connect_active_notify(move |r| {
            if g.quiet() {
                return;
            }
            let on = r.is_active();
            c.write(move |cl| async move { cl.tiles_set(on).await }, |_| {});
        });
        let c = ctx.clone();
        save.connect_apply(move |e| {
            let name = e.text().trim().to_string();
            if name.is_empty() {
                return;
            }
            e.set_text("");
            let c2 = c.clone();
            c.call(
                move |cl| async move { cl.tiles_capture_layout(&name).await },
                move |_| {
                    c2.toast("Saving the open windows (needs Tiles on)");
                },
            );
        });
    }

    let show = {
        let ctx = ctx.clone();
        move |st: TilesState| {
            guard.hold(|| snap.set_active(st.snap));
            for r in rows.borrow_mut().drain(..) {
                layouts.remove(&r);
            }
            for l in st.layouts {
                let row = adw::ActionRow::builder()
                    .title(&l.name)
                    .subtitle(format!("{} windows", l.windows.len()))
                    .build();
                let restore = gtk::Button::builder()
                    .label("Restore")
                    .valign(gtk::Align::Center)
                    .build();
                let delete = gtk::Button::builder()
                    .icon_name("user-trash-symbolic")
                    .tooltip_text("Delete")
                    .valign(gtk::Align::Center)
                    .build();
                delete.add_css_class("flat");
                let (c, n) = (ctx.clone(), l.name.clone());
                restore.connect_clicked(move |_| {
                    let n = n.clone();
                    c.call(
                        move |cl| async move { cl.tiles_restore_layout(&n).await },
                        |_| {},
                    );
                });
                let (c, n) = (ctx.clone(), l.name.clone());
                delete.connect_clicked(move |_| {
                    let (c2, n2) = (c.clone(), n.clone());
                    c.confirm(
                        &format!("Delete “{n}”?"),
                        "The saved layout is removed.",
                        "Delete",
                        move || {
                            let n = n2.clone();
                            c2.call(
                                move |cl| async move { cl.tiles_delete_layout(&n).await },
                                |_| {},
                            );
                        },
                    );
                });
                row.add_suffix(&restore);
                row.add_suffix(&delete);
                layouts.add(&row);
                rows.borrow_mut().push(row);
            }
        }
    };
    let reload: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || ctx.call(|cl| async move { cl.tiles_state().await }, show.clone()))
    };
    Page {
        key: "tiles",
        title: "Tiles",
        icon: "view-grid-symbolic",
        widget,
        reload,
    }
}
