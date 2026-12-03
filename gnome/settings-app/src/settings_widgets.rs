//! Widgets page: the look shared by every desktop widget, and how many are placed.

use std::rc::Rc;

use adw::prelude::*;
use dp_client::WidgetsState;

use crate::settings_catalog::shell;
use crate::settings_core::Ctx;
use crate::settings_rows::{group, note, Combo, Guard, Page};

pub fn page(ctx: &Ctx) -> Page {
    let widget = adw::PreferencesPage::new();
    let guard = Guard::default();
    let g = group("", "");
    widget.add(&g);

    let look = Rc::new(Combo::new(
        "Look",
        "For every widget on the desktop",
        &[
            ("auto", "Follow the system"),
            ("light", "Light"),
            ("dark", "Dark"),
            ("clear", "Clear"),
            ("tinted", "Tinted"),
        ],
    ));
    let count = adw::ActionRow::builder().title("On the desktop").build();
    g.add(&look.row);
    g.add(&count);
    g.add(&note(if shell() == "cosmic" {
        "Add widgets with: dockplus call widgets.add (a picker is still to come on COSMIC)."
    } else {
        "Add, move and resize widgets on the desktop: right-click it and choose Add Widget. Turn Widgets on under General."
    }));

    {
        let (c, gd, l) = (ctx.clone(), guard.clone(), look.clone());
        look.row.connect_selected_notify(move |_| {
            if gd.quiet() {
                return;
            }
            let v = l.selected_value();
            c.write(
                move |cl| async move { cl.widgets_set_appearance(v).await },
                |_| {},
            );
        });
    }
    let show = move |st: WidgetsState| {
        guard.hold(|| look.select_value(&st.appearance));
        let n = st.instances.len();
        count.set_subtitle(&match n {
            0 => "No widgets yet".to_string(),
            1 => "1 widget".to_string(),
            n => format!("{n} widgets"),
        });
    };
    let show = Rc::new(show);
    let reload: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            let show = show.clone();
            ctx.call(
                |cl| async move { cl.widgets_state().await },
                move |st| show(st),
            );
        })
    };
    Page {
        key: "widgets",
        title: "Widgets",
        icon: "view-paged-symbolic",
        widget,
        reload,
    }
}
