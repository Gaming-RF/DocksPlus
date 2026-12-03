//! Face Unlock page: on/off, strictness, why it is (not) ready, and the setup checks (Howdy, IR camera, PAM gate).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use dp_client::UnlockState;

use crate::settings_core::Ctx;
use crate::settings_rows::{group, note, switch, Combo, Guard, Page};

pub fn page(ctx: &Ctx) -> Page {
    let widget = adw::PreferencesPage::new();
    let guard = Guard::default();

    let main = group("", "");
    let on = switch(
        "Face Unlock",
        "Off by default. Needs an infrared camera and Howdy",
    );
    let strict = Rc::new(Combo::new(
        "Strictness",
        "Stricter asks you to turn your head when prompted",
        &[
            ("relaxed", "Relaxed"),
            ("standard", "Standard"),
            ("strict", "Strict"),
        ],
    ));
    let state = adw::ActionRow::builder().title("Status").build();
    main.add(&on);
    main.add(&strict.row);
    main.add(&state);
    widget.add(&main);

    let checks = group("Setup", "Set up once as root: see packaging/linux/pam/README.md. DockPlus never edits PAM or sees your password.");
    widget.add(&checks);
    let rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::default();
    checks.add(&note(
        "After a restart, 3 failed looks, or a password change, your password is needed once.",
    ));

    {
        let (c, g) = (ctx.clone(), guard.clone());
        on.connect_active_notify(move |r| {
            if g.quiet() {
                return;
            }
            let v = r.is_active();
            c.write(
                move |cl| async move { cl.module_set("unlock", v).await },
                |_| {},
            );
        });
        let (c, g, s) = (ctx.clone(), guard.clone(), strict.clone());
        strict.row.connect_selected_notify(move |_| {
            if g.quiet() {
                return;
            }
            let v = s.selected_value();
            c.write(move |cl| async move { cl.unlock_set(v).await }, |_| {});
        });
    }

    let show = move |st: UnlockState| {
        guard.hold(|| {
            on.set_active(st.on);
            strict.select_value(&st.strictness);
        });
        state.set_subtitle(&if st.ready {
            "Ready on the lock screen".to_string()
        } else {
            st.blocked_text.clone()
        });
        for r in rows.borrow_mut().drain(..) {
            checks.remove(&r);
        }
        for ch in st.checks {
            let row = adw::ActionRow::builder()
                .title(&ch.name)
                .subtitle(&ch.detail)
                .build();
            let icon = if ch.ok {
                "object-select-symbolic"
            } else {
                "dialog-warning-symbolic"
            };
            row.add_prefix(&gtk::Image::from_icon_name(icon));
            checks.add(&row);
            rows.borrow_mut().push(row);
        }
    };
    let show = Rc::new(show);
    let reload: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            let show = show.clone();
            ctx.call(
                |cl| async move { cl.unlock_state().await },
                move |st| show(st),
            );
        })
    };
    Page {
        key: "unlock",
        title: "Face Unlock",
        icon: "camera-web-symbolic",
        widget,
        reload,
    }
}
