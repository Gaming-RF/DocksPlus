//! Row helpers shared by the pages: switch / combo / spin rows, a reload guard, and the Page bundle the window shows.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

/// Refreshes a page from the core.
pub type Reload = Rc<dyn Fn()>;

/// One sidebar entry: its page and how to refresh it from the core.
pub struct Page {
    pub key: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub widget: adw::PreferencesPage,
    pub reload: Reload,
}

/// True while a page writes the core's values into its rows, so their change handlers don't send them back.
#[derive(Clone, Default)]
pub struct Guard(Rc<Cell<bool>>);

impl Guard {
    pub fn quiet(&self) -> bool {
        self.0.get()
    }

    pub fn hold(&self, f: impl FnOnce()) {
        self.0.set(true);
        f();
        self.0.set(false);
    }
}

pub fn group(title: &str, description: &str) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(title).build();
    if !description.is_empty() {
        g.set_description(Some(description));
    }
    g
}

pub fn switch(title: &str, subtitle: &str) -> adw::SwitchRow {
    adw::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .build()
}

/// A combo of (value, label) choices; `selected_value` / `select_value` map between them.
pub struct Combo {
    pub row: adw::ComboRow,
    values: Vec<&'static str>,
}

impl Combo {
    pub fn new(title: &str, subtitle: &str, choices: &[(&'static str, &str)]) -> Self {
        let labels: Vec<&str> = choices.iter().map(|c| c.1).collect();
        let row = adw::ComboRow::builder()
            .title(title)
            .subtitle(subtitle)
            .model(&gtk::StringList::new(&labels))
            .build();
        Combo {
            row,
            values: choices.iter().map(|c| c.0).collect(),
        }
    }

    pub fn selected_value(&self) -> &'static str {
        self.values
            .get(self.row.selected() as usize)
            .copied()
            .unwrap_or("")
    }

    pub fn select_value(&self, v: &str) {
        if let Some(i) = self.values.iter().position(|x| *x == v) {
            self.row.set_selected(i as u32);
        }
    }
}

pub fn spin(
    title: &str,
    subtitle: &str,
    min: f64,
    max: f64,
    step: f64,
    digits: u32,
) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(min, max, step);
    row.set_title(title);
    row.set_subtitle(subtitle);
    row.set_digits(digits);
    row
}

/// A plain row with a button at the end.
pub fn button_row(title: &str, subtitle: &str, label: &str) -> (adw::ActionRow, gtk::Button) {
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(subtitle)
        .build();
    let b = gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build();
    row.add_suffix(&b);
    (row, b)
}

/// A read-only note row (wraps; for hints like where COSMIC keeps an option).
pub fn note(text: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().subtitle(text).build();
    row.set_subtitle_selectable(true);
    row
}
