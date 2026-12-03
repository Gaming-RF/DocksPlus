//! Network provider: down/up speed per physical interface and in total (Linux: /proc/net/dev).

use std::time::Instant;

use serde::Serialize;

use crate::rate::Rate;
use crate::Provider;

/// Matches `type.NetIface` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NetIface {
    pub name: String,
    pub rx_bps: u64,
    pub tx_bps: u64,
}

/// Matches `type.NetSample`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NetSample {
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub interfaces: Vec<NetIface>,
}

/// `/proc/net/dev` -> (name, rx bytes, tx bytes) for interfaces `keep` accepts.
pub fn parse_net_dev(s: &str, keep: &dyn Fn(&str) -> bool) -> Vec<(String, u64, u64)> {
    s.lines()
        .skip(2)
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let name = name.trim();
            let f: Vec<u64> = rest
                .split_whitespace()
                .filter_map(|x| x.parse().ok())
                .collect();
            (keep(name) && f.len() >= 9).then(|| (name.to_string(), f[0], f[8]))
        })
        .collect()
}

/// Physical interfaces only (they have a device link); tunnels and bridges would double count.
fn physical(name: &str) -> bool {
    name != "lo"
        && std::path::Path::new("/sys/class/net")
            .join(name)
            .join("device")
            .exists()
}

#[derive(Default)]
pub struct Net {
    rate: Rate,
    names: Vec<String>,
}

impl Provider for Net {
    fn id(&self) -> &'static str {
        "net"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let rows = parse_net_dev(&std::fs::read_to_string("/proc/net/dev").ok()?, &physical);
        let names: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
        if names != self.names {
            self.rate.reset(); // interface set changed: old counters do not line up
            self.names = names;
        }
        let counters = rows.iter().flat_map(|r| [r.1, r.2]).collect();
        let bps = self.rate.per_sec(Instant::now(), counters);
        let interfaces: Vec<NetIface> = rows
            .iter()
            .zip(bps.chunks(2))
            .map(|(r, b)| NetIface {
                name: r.0.clone(),
                rx_bps: b[0],
                tx_bps: b[1],
            })
            .collect();
        serde_json::to_value(NetSample {
            rx_bps: interfaces.iter().map(|i| i.rx_bps).sum(),
            tx_bps: interfaces.iter().map(|i| i.tx_bps).sum(),
            interfaces,
        })
        .ok()
    }

    fn reset(&mut self) {
        self.rate.reset();
        self.names.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_dev_fixture() {
        let s = "Inter-|   Receive |  Transmit\n face |bytes packets|bytes\n    lo: 133 21 0 0 0 0 0 0 133 21 0 0 0 0 0 0\n  wlp3s0: 5000 10 0 0 0 0 0 0 700 5 0 0 0 0 0 0\n";
        let rows = parse_net_dev(s, &|n| n != "lo");
        assert_eq!(rows, vec![("wlp3s0".to_string(), 5000, 700)]);
    }
}
