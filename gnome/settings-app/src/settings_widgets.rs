//! Widgets page: the look shared by every desktop widget, how many are placed, and screen time (on / clear).

use std::rc::Rc;

use adw::prelude::*;
use dp_client::WidgetsState;

use crate::settings_catalog::shell;
use crate::settings_core::Ctx;
use crate::settings_rows::{button_row, group, note, switch, Combo, Guard, Page};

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
        "Add widgets below; move them with: dockplus call widgets.update."
    } else {
        "Add widgets below or from the desktop's right-click menu; drag them into place. Turn Widgets on under General."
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
    // Screen time: recorded locally from the focused app; feeds seven widgets.
    let sg = group(
        "Screen time",
        "Which app has focus, kept on this computer for 30 days.",
    );
    widget.add(&sg);
    let record = switch(
        "Record screen time",
        "For Screen Time, Focus Time, Breaks and other widgets",
    );
    let (today, clear) = button_row("Today", "", "Clear All");
    sg.add(&record);
    sg.add(&today);
    {
        let (c, gd) = (ctx.clone(), guard.clone());
        record.connect_active_notify(move |r| {
            if gd.quiet() {
                return;
            }
            let on = r.is_active();
            c.write(
                move |cl| async move { cl.widgets_set_screen_time(on).await },
                |_| {},
            );
        });
    }
    {
        let c = ctx.clone();
        let t = today.clone();
        clear.connect_clicked(move |_| {
            let (c2, t2) = (c.clone(), t.clone());
            c.confirm(
                "Clear screen time?",
                "All recorded app time is deleted.",
                "Clear",
                move || {
                    let t3 = t2.clone();
                    c2.write(
                        |cl| async move { cl.screentime_clear().await },
                        move |_| t3.set_subtitle("Nothing recorded"),
                    );
                },
            );
        });
    }
    let show_today = {
        let ctx = ctx.clone();
        move || {
            let t = today.clone();
            let since = gtk::glib::DateTime::now_local()
                .ok()
                .and_then(|d| {
                    d.add_seconds(-((d.hour() * 3600 + d.minute() * 60 + d.second()) as f64))
                        .ok()
                })
                .map_or(0, |d| d.to_unix() * 1000);
            ctx.call(
                move |cl| async move { cl.screentime_apps(since).await },
                move |apps| {
                    let ms: i64 = apps.iter().map(|a| a.ms).sum();
                    let top: Vec<String> = apps.iter().take(3).map(|a| a.name.clone()).collect();
                    t.set_subtitle(&if ms < 60_000 {
                        "Nothing recorded".to_string()
                    } else {
                        format!(
                            "{} h {} min · {}",
                            ms / 3_600_000,
                            ms / 60_000 % 60,
                            top.join(", ")
                        )
                    });
                },
            );
        }
    };
    let lists = crate::settings_widget_list::Lists::new(ctx, &widget);
    let show_lists = lists.clone();
    let show = move |st: WidgetsState| {
        show_lists.show(&st);
        guard.hold(|| {
            look.select_value(&st.appearance);
            record.set_active(st.screen_time);
        });
        show_today();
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
            let (show, lists, c) = (show.clone(), lists.clone(), ctx.clone());
            // Notes first (the Note widget's picker), then the state.
            ctx.call(
                |cl| async move { cl.note_list().await },
                move |notes| {
                    *lists.notes.borrow_mut() = notes;
                    c.call(
                        |cl| async move { cl.widgets_state().await },
                        move |st| show(st),
                    );
                },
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
