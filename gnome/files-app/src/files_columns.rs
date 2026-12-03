//! Files list columns: Name / Size / Kind / Modified on a virtualised Gtk.ColumnView; folders always first; natural name order.

use std::cmp::Ordering;

use dp_files::Entry;
use gtk::prelude::*;
use gtk::{gio, glib};

/// The Entry inside a list item (rows are glib::BoxedAnyObject(Entry)).
pub fn entry(obj: &glib::Object) -> std::cell::Ref<'_, Entry> {
    obj.downcast_ref::<glib::BoxedAnyObject>()
        .expect("row")
        .borrow::<Entry>()
}

pub fn row(e: Entry) -> glib::BoxedAnyObject {
    glib::BoxedAnyObject::new(e)
}

fn when(ms: i64) -> String {
    if ms == 0 {
        return String::new();
    }
    glib::DateTime::from_unix_local(ms / 1000)
        .and_then(|d| {
            let today = glib::DateTime::now_local()?;
            let fmt = if d.ymd() == today.ymd() {
                "%H:%M"
            } else if d.year() == today.year() {
                "%-d %b %H:%M"
            } else {
                "%-d %b %Y"
            };
            d.format(fmt)
        })
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn size(e: &Entry) -> String {
    match (e.is_dir, e.bytes) {
        (true, 0) => "…".into(),
        _ => dp_files::human_bytes(e.bytes),
    }
}

fn column(
    title: &str,
    expand: bool,
    text: fn(&Entry) -> String,
    icon: bool,
    cmp: fn(&Entry, &Entry) -> Ordering,
) -> gtk::ColumnViewColumn {
    let f = gtk::SignalListItemFactory::new();
    f.connect_setup(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        if icon {
            b.append(&gtk::Image::new());
        }
        let l = gtk::Label::new(None);
        l.set_xalign(0.0);
        l.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        b.append(&l);
        item.set_child(Some(&b));
    });
    f.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let (Some(obj), Some(b)) = (item.item(), item.child().and_downcast::<gtk::Box>()) else {
            return;
        };
        let e = entry(&obj);
        let mut child = b.first_child();
        if icon {
            if let Some(img) = child.as_ref().and_then(|c| c.downcast_ref::<gtk::Image>()) {
                img.set_from_gicon(&gio::content_type_get_symbolic_icon(&mime(&e)));
            }
            child = child.and_then(|c| c.next_sibling());
        }
        if let Some(l) = child.and_downcast::<gtk::Label>() {
            l.set_text(&text(&e));
            l.set_opacity(if e.hidden { 0.6 } else { 1.0 });
        }
    });
    let c = gtk::ColumnViewColumn::new(Some(title), Some(f));
    c.set_expand(expand);
    c.set_resizable(true);
    let sorter = gtk::CustomSorter::new(move |a, b| {
        let (a, b) = (entry(a), entry(b));
        b.is_dir.cmp(&a.is_dir).then_with(|| cmp(&a, &b)).into()
    });
    c.set_sorter(Some(&sorter));
    c
}

pub fn mime(e: &Entry) -> String {
    if e.is_dir {
        return "inode/directory".into();
    }
    gio::content_type_guess(Some(&e.path), &[]).0.to_string()
}

/// The view over `store`, sorted by the clicked column (Name ascending to start).
pub fn view(store: &gio::ListStore) -> (gtk::ColumnView, gtk::MultiSelection) {
    let view = gtk::ColumnView::new(None::<gtk::MultiSelection>);
    view.set_show_column_separators(false);
    view.add_css_class("data-table");
    let name = column(
        "Name",
        true,
        |e| e.name.clone(),
        true,
        |a, b| dp_files::natural_cmp(&a.name, &b.name),
    );
    view.append_column(&name);
    view.append_column(&column("Size", false, size, false, |a, b| {
        a.bytes.cmp(&b.bytes)
    }));
    view.append_column(&column(
        "Kind",
        false,
        |e| e.kind.to_string(),
        false,
        |a, b| a.kind.cmp(b.kind),
    ));
    view.append_column(&column(
        "Modified",
        false,
        |e| when(e.modified_ms),
        false,
        |a, b| a.modified_ms.cmp(&b.modified_ms),
    ));
    let sorted = gtk::SortListModel::new(Some(store.clone()), view.sorter());
    let sel = gtk::MultiSelection::new(Some(sorted));
    view.set_model(Some(&sel));
    view.sort_by_column(Some(&name), gtk::SortType::Ascending);
    (view, sel)
}

/// Selected entries, in view order.
pub fn selected(sel: &gtk::MultiSelection) -> Vec<Entry> {
    let set = sel.selection();
    let mut out = vec![];
    if let Some((mut it, first)) = gtk::BitsetIter::init_first(&set) {
        let mut push = |i: u32| {
            if let Some(o) = sel.item(i) {
                out.push(entry(&o).clone());
            }
        };
        push(first);
        for i in it.by_ref() {
            push(i);
        }
    }
    out
}
