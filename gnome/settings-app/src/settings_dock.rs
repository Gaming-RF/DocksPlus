//! Dock page: position, icon size, magnification, auto-hide, running dots, recents, launch animation, starter docks, tiles.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use dp_client::{DockSettings, DockState, PresetState};

use crate::settings_core::Ctx;
use crate::settings_rows::{button_row, group, spin, switch, Combo, Guard, Page};

/// Sends the settings with one change applied.
type Send = Rc<dyn Fn(&dyn Fn(&mut DockSettings))>;

pub fn page(ctx: &Ctx) -> Page {
    let widget = adw::PreferencesPage::new();
    let guard = Guard::default();
    let current: Rc<RefCell<Option<DockSettings>>> = Rc::default();

    let look = group("Look", "");
    let position = Rc::new(Combo::new(
        "Position",
        "Edge of the main screen",
        &[("bottom", "Bottom"), ("left", "Left"), ("right", "Right")],
    ));
    let size = spin(
        "Icon size",
        "Pixels; shrinks by itself when the dock is too long for the screen",
        32.0,
        96.0,
        4.0,
        0,
    );
    let magnify = spin(
        "Magnification",
        "How big icons grow under the pointer (1.0 = off)",
        1.0,
        2.0,
        0.1,
        1,
    );
    let animation = Rc::new(Combo::new(
        "Opening apps",
        "What an icon does when you open its app",
        &[("scale", "Bounce"), ("none", "Nothing")],
    ));
    let indicators = switch("Running dots", "A dot under apps that have windows open");
    look.add(&position.row);
    look.add(&size);
    look.add(&magnify);
    look.add(&animation.row);
    look.add(&indicators);

    let behave = group("Behaviour", "");
    let autohide = switch(
        "Hide automatically",
        "Slides away over windows; push the pointer to the edge to bring it back",
    );
    let recents = switch(
        "Recent apps",
        "Show apps you used lately that are not pinned",
    );
    let recent_count = spin("How many recent apps", "", 1.0, 10.0, 1.0, 0);
    behave.add(&autohide);
    behave.add(&recents);
    behave.add(&recent_count);

    let starters = group(
        "Starter docks",
        "Replace the dock's widget tiles with a ready-made set. Pinned apps and folders stay.",
    );
    let starter_rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::default();
    widget.add(&look);
    widget.add(&behave);
    widget.add(&starters);
    let tiles = crate::settings_dock_tiles::Tiles::new(ctx, &widget);

    // Every control sends the whole settings object with its one change; the core clamps and replies with the result.
    let send: Send = {
        let (ctx, guard, current) = (ctx.clone(), guard.clone(), current.clone());
        Rc::new(move |change| {
            if guard.quiet() {
                return;
            }
            let Some(mut s) = current.borrow().clone() else {
                return;
            };
            change(&mut s);
            *current.borrow_mut() = Some(s.clone());
            ctx.write(move |cl| async move { cl.dock_set(s).await }, |_| {});
        })
    };
    {
        let (s, p) = (send.clone(), position.clone());
        position
            .row
            .connect_selected_notify(move |_| s(&|d| d.position = p.selected_value().into()));
        let s = send.clone();
        size.connect_value_notify(move |r| {
            let v = r.value() as u32;
            s(&move |d| d.size = v)
        });
        let s = send.clone();
        magnify.connect_value_notify(move |r| {
            let v = (r.value() * 10.0).round() / 10.0;
            s(&move |d| d.magnify = v)
        });
        let (s, a) = (send.clone(), animation.clone());
        animation
            .row
            .connect_selected_notify(move |_| s(&|d| d.animation = a.selected_value().into()));
        let s = send.clone();
        indicators.connect_active_notify(move |r| {
            let v = r.is_active();
            s(&move |d| d.indicators = v)
        });
        let s = send.clone();
        autohide.connect_active_notify(move |r| {
            let v = r.is_active();
            s(&move |d| d.autohide = v)
        });
        let (s, rc) = (send.clone(), recent_count.clone());
        recents.connect_active_notify(move |r| {
            let v = r.is_active();
            rc.set_sensitive(v);
            s(&move |d| d.recents = v)
        });
        let s = send.clone();
        recent_count.connect_value_notify(move |r| {
            let v = r.value() as u32;
            s(&move |d| d.recent_count = v)
        });
    }

    let show = {
        let guard = guard.clone();
        move |st: DockState| {
            tiles.show(&st.items);
            let d = st.settings;
            guard.hold(|| {
                position.select_value(&d.position);
                size.set_value(d.size as f64);
                magnify.set_value(d.magnify);
                animation.select_value(if d.animation == "none" {
                    "none"
                } else {
                    "scale"
                });
                indicators.set_active(d.indicators);
                autohide.set_active(d.autohide);
                recents.set_active(d.recents);
                recent_count.set_value(d.recent_count as f64);
                recent_count.set_sensitive(d.recents);
            });
            *current.borrow_mut() = Some(d);
        }
    };

    let show_starters = {
        let ctx = ctx.clone();
        move |st: PresetState| {
            for r in starter_rows.borrow_mut().drain(..) {
                starters.remove(&r);
            }
            for p in st.presets {
                let (row, b) = button_row(&p.name, &p.blurb, "Use");
                let (c, id, name) = (ctx.clone(), p.id.clone(), p.name.clone());
                b.connect_clicked(move |_| {
                    let (c2, id) = (c.clone(), id.clone());
                    c.confirm(
                        &format!("Use the {name} dock tiles?"),
                        "The dock's widget tiles are replaced.",
                        "Replace",
                        move || {
                            let id = id.clone();
                            c2.call(
                                move |cl| async move { cl.dock_apply_starter(&id).await },
                                |_| {},
                            );
                        },
                    );
                });
                starters.add(&row);
                starter_rows.borrow_mut().push(row);
            }
        }
    };

    let reload: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            ctx.call(|cl| async move { cl.dock_state().await }, show.clone());
            ctx.call(
                |cl| async move { cl.preset_state().await },
                show_starters.clone(),
            );
        })
    };
    Page {
        key: "dock",
        title: "Dock",
        icon: "view-app-grid-symbolic",
        widget,
        reload,
    }
}
