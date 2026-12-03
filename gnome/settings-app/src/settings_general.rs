//! General page: starting setups (presets) and the module switches (catalog/modules.toml).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use dp_client::{ModuleState, PresetState};

use crate::settings_catalog::modules;
use crate::settings_core::Ctx;
use crate::settings_rows::{group, switch, Guard, Page};

pub fn page(ctx: &Ctx) -> Page {
    let widget = adw::PreferencesPage::new();
    let guard = Guard::default();

    let mods = group(
        "Modules",
        "Each part of DockPlus can be turned off; off parts cost nothing.",
    );
    let mut switches = vec![];
    for m in modules() {
        let row = switch(&m.name, &m.does);
        let (c, g, id) = (ctx.clone(), guard.clone(), m.id.clone());
        row.connect_active_notify(move |r| {
            if g.quiet() {
                return;
            }
            let (id, on) = (id.clone(), r.is_active());
            c.write(
                move |cl| async move { cl.module_set(&id, on).await },
                |_| {},
            );
        });
        mods.add(&row);
        switches.push((m.id, row));
    }

    let presets = group(
        "Starting setups",
        "Switches modules, dock tiles, island tabs and menu bar items to a ready-made set. Face Unlock is never changed.",
    );
    let preset_rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::default();
    widget.add(&presets);
    widget.add(&mods);

    let show_presets = {
        let (ctx, presets, preset_rows) = (ctx.clone(), presets.clone(), preset_rows.clone());
        move |st: PresetState| {
            for r in preset_rows.borrow_mut().drain(..) {
                presets.remove(&r);
            }
            for p in st.presets {
                let row = adw::ActionRow::builder()
                    .title(&p.name)
                    .subtitle(&p.blurb)
                    .build();
                if p.id == st.current {
                    row.add_suffix(&gtk::Image::from_icon_name("object-select-symbolic"));
                } else {
                    let b = gtk::Button::builder()
                        .label("Use")
                        .valign(gtk::Align::Center)
                        .build();
                    let (c, id, name) = (ctx.clone(), p.id.clone(), p.name.clone());
                    b.connect_clicked(move |_| {
                        let (c2, id) = (c.clone(), id.clone());
                        c.confirm(
                            &format!("Use “{name}”?"),
                            "Your modules, dock tiles, island tabs and menu bar items change to this set.",
                            "Use",
                            move || {
                                let id = id.clone();
                                c2.call(move |cl| async move { cl.preset_apply(&id).await }, |_| {});
                            },
                        );
                    });
                    row.add_suffix(&b);
                }
                presets.add(&row);
                preset_rows.borrow_mut().push(row);
            }
        }
    };

    let reload: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            let (g, sw) = (guard.clone(), switches.clone());
            ctx.call(
                |cl| async move { cl.module_list().await },
                move |list: Vec<ModuleState>| {
                    g.hold(|| {
                        for (id, row) in &sw {
                            row.set_active(list.iter().any(|m| &m.id == id && m.on));
                        }
                    });
                },
            );
            let show = show_presets.clone();
            ctx.call(|cl| async move { cl.preset_state().await }, show);
        })
    };
    Page {
        key: "general",
        title: "General",
        icon: "preferences-system-symbolic",
        widget,
        reload,
    }
}
