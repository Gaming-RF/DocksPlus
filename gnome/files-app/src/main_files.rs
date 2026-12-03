//! DockPlus Files entry: the GTK/libadwaita app; commands and shortcuts come from catalog/files-commands.toml.

mod files_actions;
mod files_columns;
mod files_dialogs;
mod files_search;
mod files_sidebar;
mod files_trace;
mod files_window;

use adw::prelude::*;
use serde::Deserialize;

pub const APP_ID: &str = "io.github.gaming_rf.DockPlus.Files";

#[derive(Debug, Clone, Deserialize)]
pub struct Command {
    pub id: String,
    pub name: String,
    pub accel: String,
}

#[derive(Deserialize)]
struct Catalog {
    command: Vec<Command>,
}

pub fn commands() -> Vec<Command> {
    toml::from_str::<Catalog>(include_str!("../../../catalog/files-commands.toml"))
        .expect("files-commands.toml")
        .command
}

fn main() -> gtk::glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gtk::gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_startup(|app| {
        for c in commands().iter().filter(|c| !c.accel.is_empty()) {
            app.set_accels_for_action(&format!("win.{}", c.id), &[c.accel.as_str()]);
        }
    });
    app.connect_activate(|app| {
        files_window::open(app, dp_files::places::home());
    });
    app.connect_open(|app, files, _| {
        for f in files {
            if let Some(p) = f.path() {
                files_window::open(app, p);
            }
        }
    });
    app.run()
}
