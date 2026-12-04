//! Files dialogs: new folder, rename (one = name; many = pattern with a live before/after preview), confirm permanent delete, Ctrl+K palette.

use std::rc::Rc;

use adw::prelude::*;
use dp_files::ops::Op;
use dp_files::rename::{self, Rule};
use dp_files::Entry;
use gtk::glib;

use crate::files_actions::run;
use crate::files_window::Win;

const PREVIEW_ROWS: usize = 6;

fn ask(
    w: &Rc<Win>,
    heading: &str,
    body: &str,
    initial: &str,
    ok: &str,
    then: impl Fn(&Rc<Win>, String, &gtk::Label) -> Option<()> + 'static,
) {
    let d = adw::AlertDialog::new(Some(heading), Some(body));
    let entry = gtk::Entry::new();
    entry.set_text(initial);
    entry.set_activates_default(true);
    let note = gtk::Label::new(None);
    note.set_wrap(true);
    note.set_xalign(0.0);
    note.add_css_class("dim-label");
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.append(&entry);
    b.append(&note);
    d.set_extra_child(Some(&b));
    d.add_responses(&[("cancel", "Cancel"), ("ok", ok)]);
    d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("ok"));
    d.set_close_response("cancel");
    let (w2, note2) = (w.clone(), note.clone());
    // Typing goes into the name (not the default button), with the part before the extension selected.
    d.set_focus(Some(&entry));
    entry.select_region(0, stem_chars(initial));
    d.connect_response(Some("ok"), move |_, _| {
        then(&w2, entry.text().to_string(), &note2);
    });
    d.present(Some(&w.window));
}

/// Characters before the extension ("notes.tar" -> 5); the whole name when there is none or it is a dotfile.
fn stem_chars(name: &str) -> i32 {
    let end = name.rfind('.').filter(|&i| i > 0).unwrap_or(name.len());
    name[..end].chars().count() as i32
}

pub fn new_folder(w: &Rc<Win>) {
    ask(w, "New Folder", "", "New Folder", "Create", |w, name, _| {
        if name.is_empty() || name.contains('/') {
            w.toast("That is not a folder name");
            return None;
        }
        let path = w.cwd.borrow().join(&name);
        run(w, Op::NewFolder { path }, format!("Created {name}"));
        Some(())
    });
}

fn dated(e: &Entry) -> (std::path::PathBuf, String) {
    let date = glib::DateTime::from_unix_local(e.modified_ms / 1000)
        .ok()
        .and_then(|d| d.format("%Y-%m-%d").ok())
        .map(|s| s.to_string())
        .unwrap_or_default();
    (e.path.clone(), date)
}

/// Before -> after lines for a rule, or the reason it cannot run.
fn preview(files: &[(std::path::PathBuf, String)], rule: &Rule) -> (String, bool) {
    match rename::plan(files, rule) {
        Err(e) => (e.to_string(), false),
        Ok(plan) => {
            let ok = plan.iter().all(|p| p.problem.is_none());
            let lines: Vec<String> = plan
                .iter()
                .take(PREVIEW_ROWS)
                .map(|p| {
                    let n = |x: &std::path::Path| {
                        x.file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    };
                    match &p.problem {
                        Some(why) => format!("{} → ✗ {why}", n(&p.from)),
                        None => format!("{} → {}", n(&p.from), n(&p.to)),
                    }
                })
                .collect();
            let more = plan.len().saturating_sub(PREVIEW_ROWS);
            (
                lines.join("\n")
                    + &if more > 0 {
                        format!("\n…and {more} more")
                    } else {
                        String::new()
                    },
                ok,
            )
        }
    }
}

pub fn rename(w: &Rc<Win>, sel: Vec<Entry>) {
    match sel.len() {
        0 => {}
        1 => {
            let e = sel[0].clone();
            let old = e.name.clone();
            ask(w, "Rename", "", &old, "Rename", move |w, name, _| {
                let files = vec![dated(&e)];
                // Whole-name plain replace: no tokens, so braces and $ in names stay as typed.
                let rule = Rule::Replace {
                    find: e.name.clone(),
                    with: name.clone(),
                    regex: false,
                    case_sensitive: true,
                };
                let plan = rename::plan(&files, &rule).ok()?;
                let pairs = match rename::runnable(&plan) {
                    Ok(p) => p,
                    Err(err) => {
                        w.toast(&err.to_string());
                        return None;
                    }
                };
                if !pairs.is_empty() {
                    run(w, Op::Rename { pairs }, format!("Renamed to {name}"));
                }
                Some(())
            });
        }
        n => batch_rename(w, sel, n),
    }
}

/// Many files: a pattern ({name} {ext} {n:03} {date}) with a live preview; Rename only runs a clean plan.
fn batch_rename(w: &Rc<Win>, sel: Vec<Entry>, n: usize) {
    let files: Vec<_> = sel.iter().map(dated).collect();
    let d = adw::AlertDialog::new(
        Some(&format!("Rename {n} Items")),
        Some("Tokens: {name} {ext} {n} {n:03} {date}"),
    );
    let entry = gtk::Entry::new();
    entry.set_text("{name}.{ext}");
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.add_css_class("monospace");
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.append(&entry);
    b.append(&label);
    d.set_extra_child(Some(&b));
    d.set_focus(Some(&entry));
    d.add_responses(&[("cancel", "Cancel"), ("ok", "Rename")]);
    d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    d.set_close_response("cancel");
    let update = {
        let (files, label, d) = (files.clone(), label.clone(), d.clone());
        move |text: &str| {
            let (t, ok) = preview(
                &files,
                &Rule::Pattern {
                    pattern: text.into(),
                    start: 1,
                },
            );
            label.set_text(&t);
            d.set_response_enabled("ok", ok);
        }
    };
    update(&entry.text());
    entry.connect_changed(move |e| update(&e.text()));
    let w2 = w.clone();
    d.connect_response(Some("ok"), move |_, _| {
        let plan = rename::plan(
            &files,
            &Rule::Pattern {
                pattern: entry.text().into(),
                start: 1,
            },
        );
        match plan
            .map_err(|e| e.to_string())
            .and_then(|p| rename::runnable(&p).map_err(|e| e.to_string()))
        {
            Ok(pairs) if !pairs.is_empty() => {
                let k = pairs.len();
                run(&w2, Op::Rename { pairs }, format!("Renamed {k} items"));
            }
            Ok(_) => {}
            Err(e) => w2.toast(&e),
        }
    });
    d.present(Some(&w.window));
}

/// Permanent delete cannot be undone: always asked, destructive style, Cancel is the default.
pub fn confirm_delete(w: &Rc<Win>, paths: Vec<std::path::PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let n = paths.len();
    let what = if n == 1 {
        paths[0]
            .file_name()
            .map(|s| format!("“{}”", s.to_string_lossy()))
            .unwrap_or_default()
    } else {
        format!("{n} items")
    };
    let d = adw::AlertDialog::new(
        Some(&format!("Delete {what} for good?")),
        Some("This cannot be undone. Move to Trash can."),
    );
    d.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
    d.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    d.set_default_response(Some("cancel"));
    d.set_close_response("cancel");
    let w2 = w.clone();
    d.connect_response(Some("delete"), move |_, _| {
        run(
            &w2,
            Op::Delete {
                paths: paths.clone(),
                confirmed: true,
            },
            format!("Deleted {what}"),
        );
    });
    d.present(Some(&w.window));
}

/// Ctrl+K: every command with its shortcut; type to filter, Enter runs the first.
pub fn palette(w: &Rc<Win>) {
    let d = adw::Dialog::new();
    d.set_title("Commands");
    d.set_content_width(420);
    let search = gtk::SearchEntry::new();
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    let cmds = crate::commands();
    for c in &cmds {
        let row = adw::ActionRow::new();
        row.set_title(&c.name);
        row.set_subtitle(&c.accel.replace('<', "").replace('>', "+"));
        row.set_activatable(true);
        row.set_widget_name(&c.id);
        list.append(&row);
    }
    let q = search.clone();
    list.set_filter_func(move |r| {
        let t = q.text().to_lowercase();
        r.downcast_ref::<adw::ActionRow>()
            .is_some_and(|r| t.is_empty() || r.title().to_lowercase().contains(&t))
    });
    let l2 = list.clone();
    search.connect_search_changed(move |_| l2.invalidate_filter());
    let (w2, d2) = (w.clone(), d.clone());
    list.connect_row_activated(move |_, r| {
        d2.close();
        let _ = WidgetExt::activate_action(&w2.window, &format!("win.{}", r.widget_name()), None);
    });
    let l3 = list.clone();
    search.connect_activate(move |_| {
        let mut i = 0;
        while let Some(r) = l3.row_at_index(i) {
            if r.is_child_visible() {
                r.activate();
                break;
            }
            i += 1;
        }
    });
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_child(Some(&list));
    scroller.set_min_content_height(360);
    let b = gtk::Box::new(gtk::Orientation::Vertical, 12);
    b.set_margin_top(12);
    b.set_margin_bottom(12);
    b.set_margin_start(12);
    b.set_margin_end(12);
    b.append(&search);
    b.append(&scroller);
    d.set_child(Some(&b));
    d.present(Some(&w.window));
    search.grab_focus();
}
