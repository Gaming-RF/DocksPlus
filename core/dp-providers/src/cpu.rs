//! CPU provider: total and per-core busy share between readings, plus 1-minute load (Linux: /proc/stat, /proc/loadavg; macOS: mac_stats).

use serde::Serialize;

use crate::{round1, Provider};

/// Matches `type.CpuSample` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CpuSample {
    /// 0–100, all cores together.
    pub usage: f64,
    /// 0–100 per core, in core order.
    pub cores: Vec<f64>,
    pub load1: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Times {
    pub busy: u64,
    pub total: u64,
}

/// `/proc/stat` -> [aggregate, cpu0, cpu1, ...]. Idle = idle + iowait; guest time is already in user.
pub fn parse_stat(s: &str) -> Vec<Times> {
    s.lines()
        .filter(|l| l.starts_with("cpu"))
        .filter_map(|l| {
            let n: Vec<u64> = l
                .split_whitespace()
                .skip(1)
                .take(8) // user nice system idle iowait irq softirq steal
                .filter_map(|x| x.parse().ok())
                .collect();
            if n.len() < 5 {
                return None;
            }
            let total: u64 = n.iter().sum();
            Some(Times {
                busy: total - n[3] - n[4],
                total,
            })
        })
        .collect()
}

pub fn parse_loadavg(s: &str) -> f64 {
    s.split_whitespace()
        .next()
        .and_then(|x| x.parse().ok())
        .unwrap_or(0.0)
}

/// Busy share (0–100) between two readings of the same cpu.
pub fn usage(prev: Times, cur: Times) -> f64 {
    let total = cur.total.saturating_sub(prev.total);
    if total == 0 {
        return 0.0;
    }
    round1(cur.busy.saturating_sub(prev.busy) as f64 * 100.0 / total as f64)
}

pub fn sample_from(prev: &[Times], cur: &[Times], load1: f64) -> Option<CpuSample> {
    if prev.len() != cur.len() || cur.is_empty() {
        return None;
    }
    let mut u = prev.iter().zip(cur).map(|(p, c)| usage(*p, *c));
    Some(CpuSample {
        usage: u.next()?,
        cores: u.collect(),
        load1,
    })
}

#[derive(Default)]
pub struct Cpu {
    prev: Vec<Times>,
}

impl Provider for Cpu {
    fn id(&self) -> &'static str {
        "cpu"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        #[cfg(target_os = "macos")]
        let (cur, load) = (crate::mac_stats::cpu_times()?, crate::mac_stats::load1());
        #[cfg(not(target_os = "macos"))]
        let (cur, load) = (
            parse_stat(&std::fs::read_to_string("/proc/stat").ok()?),
            std::fs::read_to_string("/proc/loadavg")
                .map(|s| parse_loadavg(&s))
                .unwrap_or(0.0),
        );
        let out = sample_from(&self.prev, &cur, load);
        self.prev = cur;
        serde_json::to_value(out?).ok()
    }

    fn reset(&mut self) {
        self.prev.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 50 0 50 400 0 0 0 0 0 0\ncpu1 50 0 50 400 0 0 0 0 0 0\nintr 1 2 3\n";
    const B: &str = "cpu  200 0 200 900 100 0 0 0 0 0\ncpu0 150 0 150 400 0 0 0 0 0 0\ncpu1 50 0 50 500 100 0 0 0 0 0\nintr 1 2 3\n";

    #[test]
    fn usage_from_two_readings() {
        let s = sample_from(&parse_stat(A), &parse_stat(B), 1.5).unwrap();
        assert_eq!(s.usage, 50.0); // 200 busy of 400
        assert_eq!(s.cores, vec![100.0, 0.0]);
        assert_eq!(s.load1, 1.5);
    }

    #[test]
    fn first_reading_has_no_sample() {
        assert!(sample_from(&[], &parse_stat(A), 0.0).is_none());
        assert_eq!(parse_loadavg("3.08 2.25 1.34 4/3399 26215"), 3.08);
    }
}
