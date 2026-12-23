//! DockPlus Settings entry: one window for every module's options; `dockplus-settings <page>` opens a page (e.g. dock).

mod settings_catalog;
mod settings_clipboard;
mod settings_core;
mod settings_dock;
mod settings_dock_tiles;
mod settings_general;
mod settings_island;
mod settings_lyrics;
mod settings_menubar;
mod settings_rows;
mod settings_tiles;
mod settings_unlock;
mod settings_widget_list;
mod settings_widget_options;
mod settings_widgets;
mod settings_window;

use adw::prelude::*;

pub const APP_ID: &str = "io.github.gaming_rf.DockPlus.Settings";

fn main() -> gtk::glib::ExitCode {
    // Page from the command line; GTK must not see it as a file to open.
    let page = std::env::args().nth(1).filter(|a| !a.starts_with('-'));
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        // A second launch focuses the open window.
        if let Some(w) = app.active_window() {
            w.present();
            return;
        }
        settings_window::build(app, page.as_deref()).present();
    });
    app.run_with_args::<&str>(&[])
}
