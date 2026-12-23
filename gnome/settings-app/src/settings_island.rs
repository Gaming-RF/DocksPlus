//! Island page: pick a set of tabs, switch single tabs, the little signs (catalog/island-tabs.toml), web album art.

use std::rc::Rc;

use adw::prelude::*;
use dp_client::IslandState;

use crate::settings_catalog::{here, island_sets, island_signs, island_tabs, title_case};
use crate::settings_core::Ctx;
use crate::settings_lyrics;
use crate::settings_rows::{group, switch, Combo, Guard, Page};

pub fn page(ctx: &Ctx) -> Page {
    let widget = adw::PreferencesPage::new();
    let guard = Guard::default();

    // Set names are ids; leak them once so Combo can hold &'static str (a handful of short strings).
    let sets: Vec<&'static str> = island_sets()
        .into_iter()
        .map(|s| &*Box::leak(s.into_boxed_str()))
        .collect();
    let mut choices: Vec<(&'static str, String)> =
        sets.iter().map(|s| (*s, title_case(s))).collect();
    choices.push(("", "Your own".into()));
    let labels: Vec<(&'static str, &str)> = choices.iter().map(|(v, l)| (*v, l.as_str())).collect();
    let set = Rc::new(Combo::new(
        "Set",
        "Turns a group of tabs on and the rest off",
        &labels,
    ));

    let tabs_group = group("Tabs", "What the island shows when you open it");
    let tabs: Vec<(String, adw::SwitchRow)> = island_tabs()
        .into_iter()
        .filter(here)
        .map(|t| {
            let row = switch(&t.name, &t.does);
            tabs_group.add(&row);
            (t.id, row)
        })
        .collect();

    let signs_group = group(
        "Little signs",
        "Shown briefly in the pill when something changes",
    );
    let signs: Vec<(String, adw::SwitchRow)> = island_signs()
        .into_iter()
        .filter(|s| !s.always && here(s) && !s.shells.is_empty())
        .map(|s| {
            let row = switch(&s.name, "");
            signs_group.add(&row);
            (s.id, row)
        })
        .collect();

    let sets_group = group("", "");
    sets_group.add(&set.row);
    widget.add(&sets_group);
    widget.add(&tabs_group);
    if !signs.is_empty() {
        widget.add(&signs_group);
    }
    let media_group = group("Now Playing", "");
    let remote_art = switch(
        "Album art from the web",
        "Download cover art that players only give as a link (off: no request is made)",
    );
    media_group.add(&remote_art);
    widget.add(&media_group);
    let lyrics = settings_lyrics::rows(ctx);
    widget.add(&lyrics.group);
    {
        let (c, g) = (ctx.clone(), guard.clone());
        remote_art.connect_active_notify(move |r| {
            if g.quiet() {
                return;
            }
            let on = r.is_active();
            c.write(
                move |cl| async move { cl.island_set_remote_art(on).await },
                |_| {},
            );
        });
    }

    {
        let (c, g, s) = (ctx.clone(), guard.clone(), set.clone());
        set.row.connect_selected_notify(move |_| {
            let v = s.selected_value();
            if g.quiet() || v.is_empty() {
                return;
            }
            c.call(
                move |cl| async move { cl.island_apply_set(v).await },
                |_| {},
            );
        });
    }
    // A tab switch sends the full list in catalog order; tabs this desktop doesn't draw keep their state.
    let all_ids: Vec<String> = island_tabs().into_iter().map(|t| t.id).collect();
    let last: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    for (id, row) in &tabs {
        let (c, g, id, all, last) = (
            ctx.clone(),
            guard.clone(),
            id.clone(),
            all_ids.clone(),
            last.clone(),
        );
        row.connect_active_notify(move |r| {
            if g.quiet() {
                return;
            }
            let mut on: Vec<String> = last
                .borrow()
                .iter()
                .filter(|t| **t != id)
                .cloned()
                .collect();
            if r.is_active() {
                on.push(id.clone());
            }
            let ordered: Vec<String> = all.iter().filter(|t| on.contains(t)).cloned().collect();
            *last.borrow_mut() = ordered.clone();
            c.write(
                move |cl| async move { cl.island_set_tabs(ordered).await },
                |_| {},
            );
        });
    }
    for (id, row) in &signs {
        let (c, g, id) = (ctx.clone(), guard.clone(), id.clone());
        row.connect_active_notify(move |r| {
            if g.quiet() {
                return;
            }
            let (id, on) = (id.clone(), r.is_active());
            c.write(
                move |cl| async move { cl.island_set_sign(&id, on).await },
                |_| {},
            );
        });
    }

    let show = move |st: IslandState| {
        guard.hold(|| {
            set.select_value(st.set.as_deref().unwrap_or(""));
            for (id, row) in &tabs {
                row.set_active(st.tabs.contains(id));
            }
            for (id, row) in &signs {
                row.set_active(st.signs.contains(id));
            }
            remote_art.set_active(st.remote_art);
        });
        *last.borrow_mut() = st.tabs;
    };
    let show = Rc::new(show);
    let reload: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            (lyrics.reload)();
            let show = show.clone();
            ctx.call(
                |cl| async move { cl.island_state().await },
                move |st| show(st),
            );
        })
    };
    Page {
        key: "island",
        title: "Island",
        icon: "media-playback-start-symbolic",
        widget,
        reload,
    }
}
