//! Files sidebar: Favorites (XDG folders), Tools (Large Files, Duplicates, Trash); rows carry their target in the widget name.

use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;

use crate::files_window::Win;

pub fn sidebar(win: &Rc<Win>) -> gtk::ScrolledWindow {
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    let header = |t: &str| {
        let l = gtk::Label::new(Some(t));
        l.add_css_class("heading");
        l.set_xalign(0.0);
        l.set_margin_start(12);
        l.set_margin_top(12);
        let r = gtk::ListBoxRow::new();
        r.set_child(Some(&l));
        r.set_selectable(false);
        r.set_activatable(false);
        r
    };
    let item = |icon: &str, text: &str, target: &str| {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        b.append(&gtk::Image::from_icon_name(icon));
        b.append(&gtk::Label::new(Some(text)));
        let r = gtk::ListBoxRow::new();
        r.set_child(Some(&b));
        r.set_widget_name(target);
        r.update_property(&[gtk::accessible::Property::Label(text)]);
        r
    };
    list.append(&header("Favorites"));
    for (name, path) in dp_files::places::favorites() {
        let icon = if name == "Home" {
            "user-home-symbolic"
        } else {
            "folder-symbolic"
        };
        list.append(&item(icon, name, &format!("path:{}", path.display())));
    }
    list.append(&header("Tools"));
    list.append(&item(
        "drive-harddisk-symbolic",
        "Large Files",
        "action:large-files",
    ));
    list.append(&item(
        "edit-copy-symbolic",
        "Duplicates",
        "action:duplicates",
    ));
    list.append(&item(
        "user-trash-symbolic",
        "Trash",
        &format!(
            "path:{}",
            dp_files::trash::home_trash().join("files").display()
        ),
    ));
    let w = win.clone();
    list.connect_row_activated(move |_, r| {
        let name = r.widget_name();
        if let Some(p) = name.strip_prefix("path:") {
            w.go(PathBuf::from(p));
        } else if let Some(a) = name.strip_prefix("action:") {
            let _ = WidgetExt::activate_action(&w.window, &format!("win.{a}"), None);
        }
    });
    let s = gtk::ScrolledWindow::new();
    s.set_child(Some(&list));
    s.set_width_request(200);
    s
}
