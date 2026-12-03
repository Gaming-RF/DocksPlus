//! Tiles page: snap areas, size picker grid, Todo mode strip, saved window layouts; GNOME only (COSMIC cannot move windows).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use dp_client::TilesState;

use crate::settings_catalog::shell;
use crate::settings_core::Ctx;
use crate::settings_rows::{group, note, spin, switch, Combo, Guard, Page};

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
         Ctrl+Alt+Enter fills the screen. GNOME's own edge tiling is off while Tiles is on. \
         Super+drag moves a window from anywhere, Super+right-drag resizes it.",
    ));
    let snap = switch(
        "Snap areas",
        "Drag a window to an edge or corner to place it there",
    );
    main.add(&snap);

    let tools = group("Tools", "Ctrl+Alt+Space: size picker. Ctrl+Alt+B: Todo mode (again turns it off); Ctrl+Alt+N refits.");
    let cols = spin("Size picker columns", "", 4.0, 12.0, 1.0, 0);
    let grid_rows = spin("Size picker rows", "", 3.0, 8.0, 1.0, 0);
    let side = Rc::new(Combo::new(
        "Todo strip side",
        "Where the Todo window lives",
        &[("right", "Right"), ("left", "Left")],
    ));
    let width = spin(
        "Todo strip width",
        "Percent of the screen",
        10.0,
        50.0,
        5.0,
        0,
    );
    tools.add(&cols);
    tools.add(&grid_rows);
    tools.add(&side.row);
    tools.add(&width);
    widget.add(&tools);

    let layouts = group(
        "Window layouts",
        "Save where your windows are, and put them back later. Ctrl+Alt+Super+1 to 4 restore the first four; \
         plugging in the displays a layout was saved on restores it.",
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
            c.write(
                move |cl| async move { cl.tiles_set(Some(on), None, None, None, None).await },
                |_| {},
            );
        });
        let (c, g) = (ctx.clone(), guard.clone());
        cols.connect_value_notify(move |r| {
            let v = r.value() as u32;
            if !g.quiet() {
                c.write(
                    move |cl| async move { cl.tiles_set(None, Some(v), None, None, None).await },
                    |_| {},
                );
            }
        });
        let (c, g) = (ctx.clone(), guard.clone());
        grid_rows.connect_value_notify(move |r| {
            let v = r.value() as u32;
            if !g.quiet() {
                c.write(
                    move |cl| async move { cl.tiles_set(None, None, Some(v), None, None).await },
                    |_| {},
                );
            }
        });
        let (c, g, sd) = (ctx.clone(), guard.clone(), side.clone());
        side.row.connect_selected_notify(move |_| {
            let v = sd.selected_value().to_string();
            if !g.quiet() {
                c.write(
                    move |cl| async move { cl.tiles_set(None, None, None, Some(v), None).await },
                    |_| {},
                );
            }
        });
        let (c, g) = (ctx.clone(), guard.clone());
        width.connect_value_notify(move |r| {
            let v = r.value() as u32;
            if !g.quiet() {
                c.write(
                    move |cl| async move { cl.tiles_set(None, None, None, None, Some(v)).await },
                    |_| {},
                );
            }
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
            guard.hold(|| {
                snap.set_active(st.snap);
                cols.set_value(st.grid_cols as f64);
                grid_rows.set_value(st.grid_rows as f64);
                side.select_value(&st.todo_side);
                width.set_value(st.todo_percent as f64);
            });
            for r in rows.borrow_mut().drain(..) {
                layouts.remove(&r);
            }
            for (i, l) in st.layouts.into_iter().enumerate() {
                let keys = if i < 4 {
                    format!(" · Ctrl+Alt+Super+{}", i + 1)
                } else {
                    String::new()
                };
                let row = adw::ActionRow::builder()
                    .title(&l.name)
                    .subtitle(format!("{} windows{keys}", l.windows.len()))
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
