//! dockplus-cosmic-applet entry: runs the DockPlus Timers applet inside cosmic-panel.

mod core_link;
mod timers_applet;

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<timers_applet::TimersApplet>(())
}
