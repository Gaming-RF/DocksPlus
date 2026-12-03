//! Dev servers provider: the user's own processes listening on TCP ports >= 1024 (/proc/net/tcp{,6} + /proc/<pid>/fd).

use std::collections::{BTreeMap, HashMap};
use std::fs;

use serde::Serialize;

use crate::Provider;

/// Desktop services that listen but are not something you are developing.
const NOT_DEV: &[&str] = &[
    "gnome-shell",
    "dockplusd",
    "kdeconnectd",
    "gsd-sharing",
    "spotify",
    "steam",
    "steamwebhelper",
    "discord",
    "syncthing",
    "cupsd",
    "chrome",
    "chromium",
    "firefox",
    "code",
    "slack",
    "zoom",
    "ollama",
    "cloudflared",
    "qemu",
    "claude",
    "ssh",
    "lima",
    "obs",
];

/// Matches `type.DevServer`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DevServer {
    pub port: u32,
    pub process: String,
    pub pid: u32,
    pub url: String,
}

/// Listening sockets in one /proc/net/tcp file: inode -> port (only our uid, ports >= 1024).
pub fn listening(text: &str, uid: u32) -> HashMap<u64, u32> {
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            if f.len() < 10 || f[3] != "0A" || f[7].parse::<u32>().ok()? != uid {
                return None;
            }
            let port = u32::from_str_radix(f[1].rsplit(':').next()?, 16).ok()?;
            (port >= 1024).then_some((f[9].parse().ok()?, port))
        })
        .collect()
}

fn uid() -> u32 {
    unsafe { libc::getuid() }
}

pub struct DevServers;

impl Provider for DevServers {
    fn id(&self) -> &'static str {
        "devservers"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let me = uid();
        let mut socks: HashMap<u64, u32> = HashMap::new();
        for f in ["/proc/net/tcp", "/proc/net/tcp6"] {
            socks.extend(listening(&fs::read_to_string(f).unwrap_or_default(), me));
        }
        let mut by_port: BTreeMap<u32, DevServer> = BTreeMap::new();
        if !socks.is_empty() {
            for p in fs::read_dir("/proc").into_iter().flatten().flatten() {
                let Ok(pid) = p.file_name().to_string_lossy().parse::<u32>() else {
                    continue;
                };
                let Ok(fds) = fs::read_dir(p.path().join("fd")) else {
                    continue;
                }; // others' processes: no access
                let name = fs::read_to_string(p.path().join("comm"))
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let lower = name.to_ascii_lowercase();
                if NOT_DEV.iter().any(|n| lower.starts_with(n)) {
                    continue;
                }
                for fd in fds.flatten() {
                    let Ok(target) = fs::read_link(fd.path()) else {
                        continue;
                    };
                    let t = target.to_string_lossy();
                    let Some(inode) = t.strip_prefix("socket:[").and_then(|r| r.strip_suffix(']'))
                    else {
                        continue;
                    };
                    if let Some(port) = inode.parse().ok().and_then(|i: u64| socks.get(&i)) {
                        by_port.entry(*port).or_insert(DevServer {
                            port: *port,
                            process: name.clone(),
                            pid,
                            url: format!("http://localhost:{port}"),
                        });
                    }
                }
            }
        }
        let servers: Vec<DevServer> = by_port.into_values().collect();
        Some(serde_json::json!({ "servers": servers }))
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_listeners() {
        let t = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 0100007F:0BB8 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 111 1\n\
   1: 0100007F:0016 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 222 1\n\
   2: 0100007F:1F90 0100007F:9C40 01 00000000:00000000 00:00000000 00000000  1000        0 333 1\n";
        let l = super::listening(t, 1000);
        assert_eq!(l.len(), 1, "own, listening, port >= 1024 only");
        assert_eq!(l[&111], 3000);
    }
}
