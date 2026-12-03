//! Widget option fields for the Settings app: an entry, several lines, a folder (with a chooser) or a note picker.

use std::rc::Rc;

use adw::prelude::*;
use dp_client::{Note, WidgetOptionDef};

use crate::settings_core::Ctx;

/// One option row; `set` saves the new value (empty removes the option).
pub fn option_row(
    ctx: &Ctx,
    notes: &[Note],
    o: &WidgetOptionDef,
    value: &str,
    set: Rc<dyn Fn(String)>,
) -> gtk::Widget {
    if o.kind == "note" {
        let notes = notes.to_vec();
        let mut labels = vec!["Newest note".to_string()];
        labels.extend(notes.iter().map(|n| {
            n.body
                .lines()
                .next()
                .unwrap_or("Empty note")
                .chars()
                .take(40)
                .collect()
        }));
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let c = adw::ComboRow::builder()
            .title(&o.label)
            .subtitle(&o.hint)
            .model(&gtk::StringList::new(&refs))
            .build();
        c.set_selected(
            notes
                .iter()
                .position(|n| n.id == value)
                .map_or(0, |p| p as u32 + 1),
        );
        c.connect_selected_notify(move |c| {
            let i = c.selected() as usize;
            set(if i == 0 {
                String::new()
            } else {
                notes[i - 1].id.clone()
            });
        });
        return c.upcast();
    }
    if o.kind == "lines" {
        return lines_row(o, value, move |t| set(t));
    }
    let e = adw::EntryRow::builder()
        .title(format!("{} — {}", o.label, o.hint))
        .show_apply_button(true)
        .build();
    e.set_text(value);
    {
        let set = set.clone();
        e.connect_apply(move |e| set(e.text().to_string()));
    }
    if o.kind == "folder" {
        let b = gtk::Button::builder()
            .icon_name("folder-open-symbolic")
            .valign(gtk::Align::Center)
            .build();
        b.add_css_class("flat");
        let (win, e2) = (ctx.window.clone(), e.clone());
        b.connect_clicked(move |_| {
            let (e3, set) = (e2.clone(), set.clone());
            gtk::FileDialog::builder()
                .title("Choose a folder")
                .build()
                .select_folder(Some(&win), gtk::gio::Cancellable::NONE, move |r| {
                    if let Some(p) = r.ok().and_then(|f| f.path()) {
                        let p = p.to_string_lossy().into_owned();
                        e3.set_text(&p);
                        set(p);
                    }
                });
        });
        e.add_suffix(&b);
    }
    e.upcast()
}

/// A several-line option: a text box and a Save button (lines are kept as typed).
fn lines_row(o: &WidgetOptionDef, value: &str, set: impl Fn(String) + 'static) -> gtk::Widget {
    let bx = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .margin_top(10)
        .margin_bottom(10)
        .margin_start(12)
        .margin_end(12)
        .build();
    let head = gtk::Label::builder().label(&o.label).xalign(0.0).build();
    let hint = gtk::Label::builder()
        .label(&o.hint)
        .xalign(0.0)
        .wrap(true)
        .build();
    hint.add_css_class("dim-label");
    hint.add_css_class("caption");
    let text = gtk::TextView::builder()
        .monospace(true)
        .top_margin(6)
        .bottom_margin(6)
        .left_margin(6)
        .right_margin(6)
        .build();
    text.buffer().set_text(value);
    let frame = gtk::Frame::builder()
        .child(&text)
        .height_request(80)
        .build();
    let save = gtk::Button::builder()
        .label("Save")
        .halign(gtk::Align::End)
        .build();
    save.connect_clicked(move |_| {
        let b = text.buffer();
        let t = b.text(&b.start_iter(), &b.end_iter(), false).to_string();
        set(t
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n"));
    });
    for w in [
        head.upcast_ref::<gtk::Widget>(),
        hint.upcast_ref(),
        frame.upcast_ref(),
        save.upcast_ref(),
    ] {
        bx.append(w);
    }
    gtk::ListBoxRow::builder()
        .child(&bx)
        .activatable(false)
        .build()
        .upcast()
}
