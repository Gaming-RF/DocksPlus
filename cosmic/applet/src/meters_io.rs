//! Disk and Network meters: free space and read/write speed; per-interface down/up speed.

use crate::meters::{Line, Meter, Samples, WAIT};
use crate::units::{bytes, rate, share, short};

#[derive(Default)]
pub struct Disk;
impl Meter for Disk {
    const APP_ID: &'static str = "io.github.gaming_rf.DockPlus.Disk";
    const ID: &'static str = "disk";
    const ICON: &'static str = "drive-harddisk-symbolic";
    const WATCH: &'static [&'static str] = &["disk"];
    fn panel(s: &Samples) -> String {
        s.root().map_or(WAIT.into(), |v| short(v.free_bytes))
    }
    fn popup(s: &Samples) -> Vec<Line> {
        let mut l = vec![Line::Heading("Disks".into())];
        let Some(d) = &s.disk else {
            l.push(Line::Note(WAIT.into()));
            return l;
        };
        for v in &d.volumes {
            let used = v.total_bytes - v.free_bytes;
            l.push(Line::Bar(
                format!(
                    "{}  {} free of {}",
                    v.mount,
                    bytes(v.free_bytes),
                    bytes(v.total_bytes)
                ),
                share(used, v.total_bytes) as f32,
            ));
        }
        l.push(Line::Pair("Read".into(), rate(d.read_bps)));
        l.push(Line::Pair("Write".into(), rate(d.write_bps)));
        l
    }
}

#[derive(Default)]
pub struct Network;
impl Meter for Network {
    const APP_ID: &'static str = "io.github.gaming_rf.DockPlus.Network";
    const ID: &'static str = "network";
    const ICON: &'static str = "network-transmit-receive-symbolic";
    const WATCH: &'static [&'static str] = &["net"];
    fn panel(s: &Samples) -> String {
        s.net.as_ref().map_or(WAIT.into(), |n| {
            format!("↓{} ↑{}", short(n.rx_bps), short(n.tx_bps))
        })
    }
    fn popup(s: &Samples) -> Vec<Line> {
        let mut l = vec![Line::Heading("Network".into())];
        let Some(n) = &s.net else {
            l.push(Line::Note(WAIT.into()));
            return l;
        };
        for i in &n.interfaces {
            l.push(Line::Pair(
                i.name.clone(),
                format!("↓ {}  ↑ {}", rate(i.rx_bps), rate(i.tx_bps)),
            ));
        }
        if n.interfaces.is_empty() {
            l.push(Line::Note("No network interfaces".into()));
        }
        l
    }
}
