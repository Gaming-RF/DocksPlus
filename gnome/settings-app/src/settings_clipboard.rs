//! Clipboard page: how many items are kept, pause capturing for an hour, and forget the last hour / today / everything.

use std::rc::Rc;

use adw::prelude::*;
use dp_client::ClipState;

use crate::settings_catalog::shell;
use crate::settings_core::Ctx;
use crate::settings_rows::{button_row, group, note, Page};

const HOUR_MS: i64 = 3_600_000;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn page(ctx: &Ctx) -> Page {
    let widget = adw::PreferencesPage::new();
    let g = group(
        "History",
        "Turn Clipboard on under General. Passwords from password managers are never kept.",
    );
    widget.add(&g);
    if shell() == "cosmic" {
        g.add(&note(
            "Capturing what you copy is not available on COSMIC yet.",
        ));
    }
    let (status, pause) = button_row("Saved items", "", "Pause for 1 hour");
    g.add(&status);

    let forget = group("Forget", "Pinned items are kept.");
    widget.add(&forget);
    for (range, title, label) in [
        ("hour", "Copied in the last hour", "Forget"),
        ("today", "Copied today", "Forget"),
        ("all", "Everything", "Forget All"),
    ] {
        let (row, b) = button_row(title, "", label);
        b.add_css_class("destructive-action");
        let c = ctx.clone();
        b.connect_clicked(move |_| {
            let c2 = c.clone();
            c.confirm(
                &format!("Forget: {}?", title.to_lowercase()),
                "This cannot be undone.",
                label,
                move || {
                    let c3 = c2.clone();
                    c2.call(
                        move |cl| async move { cl.clipboard_clear(range).await },
                        move |n: u32| {
                            c3.toast(&format!("{n} items forgotten"));
                        },
                    );
                },
            );
        });
        forget.add(&row);
    }

    let paused = Rc::new(std::cell::Cell::new(false));
    {
        let (c, paused) = (ctx.clone(), paused.clone());
        pause.connect_clicked(move |_| {
            let until = if paused.get() {
                None
            } else {
                Some(now_ms() + HOUR_MS)
            };
            c.write(
                move |cl| async move { cl.clipboard_pause(until).await },
                |_| {},
            );
        });
    }
    let show = move |st: ClipState| {
        let p = st.paused_until_ms.is_some_and(|t| t > now_ms());
        paused.set(p);
        pause.set_label(if p { "Resume" } else { "Pause for 1 hour" });
        let left = st
            .paused_until_ms
            .map(|t| ((t - now_ms()).max(0) + 59_999) / 60_000)
            .unwrap_or(0);
        status.set_subtitle(&if p {
            format!("{} items · paused for {left} more min", st.count)
        } else {
            format!("{} items", st.count)
        });
    };
    let show = Rc::new(show);
    let reload: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            let show = show.clone();
            ctx.call(
                |cl| async move { cl.clipboard_state().await },
                move |st| show(st),
            );
        })
    };
    Page {
        key: "clipboard",
        title: "Clipboard",
        icon: "edit-paste-symbolic",
        widget,
        reload,
    }
}
