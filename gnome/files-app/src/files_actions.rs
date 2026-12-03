//! Files actions: one GAction per catalog command; file ops run off the UI thread and end in a toast with Undo.

use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use dp_files::ops::Op;
use dp_files::Entry;
use gtk::{gdk, gio, glib};

use crate::files_columns::selected;
use crate::files_window::Win;
use crate::{files_dialogs, files_search};

pub fn open_entry(w: &Rc<Win>, e: &Entry) {
    if e.is_dir {
        w.search.set_text("");
        w.go(e.path.clone());
    } else if let Err(err) = gio::AppInfo::launch_default_for_uri(
        &gio::File::for_path(&e.path).uri(),
        gio::AppLaunchContext::NONE,
    ) {
        w.toast(&format!("No app opens {}: {err}", e.name));
    }
}

/// Runs an op in the background, then toasts (with Undo when it can be undone) and reloads.
pub fn run(w: &Rc<Win>, op: Op, done: String) {
    let (w, files) = (w.clone(), w.files.clone());
    let undoable = !matches!(op, Op::Delete { .. });
    glib::spawn_future_local(async move {
        let r = gio::spawn_blocking(move || {
            files
                .lock()
                .map_err(|e| e.to_string())?
                .run(op, &mut |_| true)
                .map_err(|e| e.to_string())
        })
        .await
        .unwrap_or_else(|_| Err("the operation stopped unexpectedly".into()));
        match r {
            Ok(()) => {
                let t = adw::Toast::new(&done);
                if undoable {
                    t.set_button_label(Some("Undo"));
                    t.set_action_name(Some("win.undo"));
                }
                w.toasts.add_toast(t);
            }
            Err(e) => w.toast(&e),
        }
        w.reload();
    });
}

fn paths(w: &Win) -> Vec<PathBuf> {
    selected(&w.sel).into_iter().map(|e| e.path).collect()
}

fn count(n: usize, what: &str) -> String {
    format!("{what} {n} item{}", if n == 1 { "" } else { "s" })
}

fn terminal(dir: &std::path::Path) -> bool {
    let tries: [(&str, Vec<String>); 4] = [
        (
            "cosmic-term",
            vec!["--working-directory".into(), dir.display().to_string()],
        ),
        (
            "kgx",
            vec![format!("--working-directory={}", dir.display())],
        ),
        (
            "gnome-terminal",
            vec![format!("--working-directory={}", dir.display())],
        ),
        ("x-terminal-emulator", vec![]),
    ];
    tries.iter().any(|(cmd, args)| {
        std::process::Command::new(cmd)
            .args(args)
            .current_dir(dir)
            .spawn()
            .is_ok()
    })
}

fn handle(w: &Rc<Win>, id: &str) {
    let cwd = w.cwd.borrow().clone();
    match id {
        "open" => {
            for e in selected(&w.sel) {
                open_entry(w, &e);
            }
        }
        "go-up" => {
            if let Some(p) = cwd.parent() {
                w.go(p.to_path_buf());
            }
        }
        "back" | "forward" => {
            let (from, to) = if id == "back" {
                (&w.back, &w.forward)
            } else {
                (&w.forward, &w.back)
            };
            let Some(p) = from.borrow_mut().pop() else {
                return;
            };
            to.borrow_mut().push(w.cwd.replace(p.clone()));
            w.load(&p);
        }
        "home" => w.go(dp_files::places::home()),
        "search" => {
            w.search.grab_focus();
        }
        "palette" => files_dialogs::palette(w),
        "new-folder" => files_dialogs::new_folder(w),
        "rename" => files_dialogs::rename(w, selected(&w.sel)),
        "copy" | "cut" => {
            let p = paths(w);
            if !p.is_empty() {
                w.toast(&count(p.len(), if id == "cut" { "Cut" } else { "Copied" }));
                w.clip.replace(Some((p, id == "cut")));
            }
        }
        "paste" => {
            let Some((from, cut)) = w.clip.borrow().clone() else {
                return;
            };
            let n = from.len();
            if cut {
                w.clip.replace(None);
                run(w, Op::Move { from, to_dir: cwd }, count(n, "Moved"));
            } else {
                run(w, Op::Copy { from, to_dir: cwd }, count(n, "Copied"));
            }
        }
        "trash" => {
            let p = paths(w);
            if !p.is_empty() {
                let n = p.len();
                run(w, Op::Trash { paths: p }, count(n, "Moved to Trash:"));
            }
        }
        "delete" => files_dialogs::confirm_delete(w, paths(w)),
        "undo" => {
            let (w, files) = (w.clone(), w.files.clone());
            glib::spawn_future_local(async move {
                let r = gio::spawn_blocking(move || {
                    files
                        .lock()
                        .map_err(|e| e.to_string())?
                        .undo()
                        .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|_| Err("undo stopped unexpectedly".into()));
                w.toast(&match r {
                    Ok(what) => format!("Undone: {what}"),
                    Err(e) => e,
                });
                w.reload();
            });
        }
        "select-all" => {
            w.sel.select_all();
        }
        "show-hidden" => {
            w.show_hidden.set(!w.show_hidden.get());
            w.reload();
        }
        "reload" => w.reload(),
        "copy-path" => {
            let p: Vec<String> = paths(w).iter().map(|p| p.display().to_string()).collect();
            let text = if p.is_empty() {
                cwd.display().to_string()
            } else {
                p.join("\n")
            };
            if let Some(d) = gdk::Display::default() {
                d.clipboard().set_text(&text);
                w.toast("Path copied");
            }
        }
        "open-terminal" => {
            if !terminal(&cwd) {
                w.toast("No terminal app found");
            }
        }
        "large-files" => files_search::large_files(w),
        "duplicates" => files_search::duplicates(w),
        "new-window" => {
            if let Some(app) = w.window.application().and_downcast::<adw::Application>() {
                crate::files_window::open(&app, cwd);
            }
        }
        other => w.toast(&format!("Unknown command {other}")),
    }
}

/// Registers every catalog command on the window.
pub fn install(w: &Rc<Win>) {
    for c in crate::commands() {
        let a = gio::SimpleAction::new(&c.id, None);
        let weak = Rc::downgrade(w);
        let id = c.id.clone();
        a.connect_activate(move |_, _| {
            if let Some(w) = weak.upgrade() {
                handle(&w, &id);
            }
        });
        w.window.add_action(&a);
    }
}
