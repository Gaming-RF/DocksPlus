//! dockplus-cosmic-shell entry: `dockplus-cosmic-shell island|dock|widgets` runs DockPlus layer surfaces on COSMIC; `clipboard` captures copies.

mod clip_capture;
mod clip_main;
mod clip_source;
mod clip_wayland;
#[path = "../../applet/src/core_link.rs"]
mod core_link; // shared with the applets: one connect/retry/event loop
mod dock_app;
mod dock_apps;
mod dock_cards;
mod dock_tasks;
mod dock_toplevels;
mod dock_view;
mod island_app;
mod island_keyboard;
mod island_signs;
mod island_tabs;
mod island_tasks;
mod island_view;
mod pointer_crossing;
mod widgets_app;
mod widgets_view;

fn main() -> cosmic::iced::Result {
    match std::env::args().nth(1).as_deref().unwrap_or("island") {
        "island" => {
            // No main window: the island is a layer surface opened in init().
            let settings = cosmic::app::Settings::default()
                .no_main_window(true)
                .exit_on_close(false);
            cosmic::app::run::<island_app::Island>(settings, ())
        }
        "dock" => {
            let settings = cosmic::app::Settings::default()
                .no_main_window(true)
                .exit_on_close(false);
            cosmic::app::run::<dock_app::Dock>(settings, ())
        }
        "widgets" => {
            let settings = cosmic::app::Settings::default()
                .no_main_window(true)
                .exit_on_close(false);
            cosmic::app::run::<widgets_app::Widgets>(settings, ())
        }
        // No surface: clipboard history capture in the background.
        "clipboard" => clip_main::run(),
        other => {
            eprintln!(
                "dockplus-cosmic-shell: unknown mode {other:?} (island, dock, widgets, clipboard)"
            );
            std::process::exit(2);
        }
    }
}
