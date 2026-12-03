//! Processes provider: top 5 by CPU and by memory, for the CPU/Memory panels (Linux: /proc/<pid>/stat).
//! Watched only while a panel is open: scanning every pid costs more than the bar items.

use std::collections::HashMap;
use std::time::Instant;

use serde::Serialize;

use crate::{round1, Provider};

const TOP: usize = 5;

/// Matches `type.Proc` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    /// % of one core since the previous reading (can exceed 100 on many cores).
    pub cpu: f64,
    pub memory_bytes: u64,
}

/// Matches `type.ProcessesSample`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProcessesSample {
    pub top_cpu: Vec<Proc>,
    pub top_memory: Vec<Proc>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stat {
    pub pid: u32,
    pub name: String,
    /// utime + stime in clock ticks.
    pub ticks: u64,
    pub rss_pages: u64,
}

/// One `/proc/<pid>/stat` line. The name sits in parentheses and may itself contain spaces or ')'.
pub fn parse_stat(s: &str) -> Option<Stat> {
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    let pid = s[..open].trim().parse().ok()?;
    let name = s[open + 1..close].to_string();
    // Fields after ")": state(3) ppid(4) ... utime(14) stime(15) ... rss(24); index from field 3.
    let rest: Vec<&str> = s[close + 1..].split_whitespace().collect();
    let f = |n: usize| rest.get(n - 3)?.parse::<u64>().ok();
    Some(Stat {
        pid,
        name,
        ticks: f(14)? + f(15)?,
        rss_pages: f(24)?,
    })
}

/// Ranks processes from two scans `secs` apart.
pub fn rank(
    prev: &HashMap<u32, u64>,
    cur: &[Stat],
    secs: f64,
    clk_tck: f64,
    page: u64,
) -> ProcessesSample {
    let mut all: Vec<Proc> = cur
        .iter()
        .map(|s| Proc {
            pid: s.pid,
            name: s.name.clone(),
            cpu: prev
                .get(&s.pid)
                .map(|p| round1(s.ticks.saturating_sub(*p) as f64 * 100.0 / (secs * clk_tck)))
                .unwrap_or(0.0),
            memory_bytes: s.rss_pages * page,
        })
        .collect();
    all.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(a.pid.cmp(&b.pid)));
    let top_cpu = all.iter().take(TOP).cloned().collect();
    all.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes).then(a.pid.cmp(&b.pid)));
    all.truncate(TOP);
    ProcessesSample {
        top_cpu,
        top_memory: all,
    }
}

#[derive(Default)]
pub struct Processes {
    prev: Option<(Instant, HashMap<u32, u64>)>,
}

fn scan() -> Vec<Stat> {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return vec![];
    };
    dir.flatten()
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        })
        .filter_map(|e| std::fs::read_to_string(e.path().join("stat")).ok())
        .filter_map(|s| parse_stat(&s))
        .collect()
}

impl Provider for Processes {
    fn id(&self) -> &'static str {
        "processes"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let now = Instant::now();
        let cur = scan();
        let ticks: HashMap<u32, u64> = cur.iter().map(|s| (s.pid, s.ticks)).collect();
        let out = self.prev.as_ref().map(|(t, prev)| {
            // SAFETY: sysconf only reads a configuration value.
            let (clk, page) = unsafe {
                (
                    libc::sysconf(libc::_SC_CLK_TCK),
                    libc::sysconf(libc::_SC_PAGESIZE),
                )
            };
            let secs = now.duration_since(*t).as_secs_f64().max(0.001);
            rank(prev, &cur, secs, clk.max(1) as f64, page.max(1) as u64)
        });
        self.prev = Some((now, ticks));
        serde_json::to_value(out?).ok()
    }

    fn reset(&mut self) {
        self.prev = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_with_odd_name() {
        let s = "1234 (Web Content) x) S 1 1234 1234 0 -1 4194560 100 0 0 0 250 50 0 0 20 0 30 0 5000 1000000 300 18446744073709551615";
        let st = parse_stat(s).unwrap();
        assert_eq!(st.pid, 1234);
        assert_eq!(st.name, "Web Content) x");
        assert_eq!(st.ticks, 300);
        assert_eq!(st.rss_pages, 300);
    }

    #[test]
    fn ranks_by_cpu_and_memory() {
        let cur = vec![
            Stat {
                pid: 1,
                name: "a".into(),
                ticks: 300,
                rss_pages: 10,
            },
            Stat {
                pid: 2,
                name: "b".into(),
                ticks: 150,
                rss_pages: 99,
            },
        ];
        let prev = HashMap::from([(1, 100), (2, 100)]);
        let s = rank(&prev, &cur, 2.0, 100.0, 4096);
        assert_eq!(s.top_cpu[0].pid, 1);
        assert_eq!(s.top_cpu[0].cpu, 100.0); // 200 ticks over 2 s at 100 Hz
        assert_eq!(s.top_cpu[1].cpu, 25.0);
        assert_eq!(s.top_memory[0].pid, 2);
        assert_eq!(s.top_memory[0].memory_bytes, 99 * 4096);
    }
}
