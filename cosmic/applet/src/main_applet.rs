//! dockplus-cosmic-applet entry: `dockplus-cosmic-applet [item]` runs one DockPlus menu bar item inside cosmic-panel.

mod core_link;
mod meters;
mod meters_io;
mod stat_applet;
mod timers_applet;
mod units;

use meters::{Cpu, Memory, Overview};
use meters_io::{Disk, Network};
use stat_applet::StatApplet;

fn main() -> cosmic::iced::Result {
    // Each .desktop entry passes its catalog id (catalog/menubar.toml); no argument = Timers (phase 1 entry).
    match std::env::args().nth(1).as_deref().unwrap_or("timers") {
        "overview" => cosmic::applet::run::<StatApplet<Overview>>(()),
        "cpu" => cosmic::applet::run::<StatApplet<Cpu>>(()),
        "memory" => cosmic::applet::run::<StatApplet<Memory>>(()),
        "disk" => cosmic::applet::run::<StatApplet<Disk>>(()),
        "network" => cosmic::applet::run::<StatApplet<Network>>(()),
        "timers" => cosmic::applet::run::<timers_applet::TimersApplet>(()),
        other => {
            eprintln!("dockplus-cosmic-applet: unknown item {other:?} (overview, cpu, memory, disk, network, timers)");
            std::process::exit(2);
        }
    }
}
