//! Memory provider: used / available / swap and pressure (Linux: /proc/meminfo, /proc/pressure/memory; macOS: mac_stats).

use serde::Serialize;

use crate::{round1, Provider};

/// Matches `type.MemorySample` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MemorySample {
    pub total_bytes: u64,
    /// total - available (what the kernel could not hand out without swapping).
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    /// PSI "some avg10": % of the last 10 s some task waited on memory. None without PSI.
    pub pressure: Option<f64>,
}

pub fn parse_meminfo(s: &str, pressure: Option<f64>) -> Option<MemorySample> {
    let kb = |key: &str| -> Option<u64> {
        s.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
            .map(|v| v * 1024)
    };
    let total = kb("MemTotal")?;
    let available = kb("MemAvailable").or_else(|| kb("MemFree"))?;
    let swap_total = kb("SwapTotal").unwrap_or(0);
    Some(MemorySample {
        total_bytes: total,
        used_bytes: total.saturating_sub(available),
        available_bytes: available,
        swap_total_bytes: swap_total,
        swap_used_bytes: swap_total.saturating_sub(kb("SwapFree").unwrap_or(swap_total)),
        pressure,
    })
}

/// `/proc/pressure/memory` -> "some avg10" value.
pub fn parse_pressure(s: &str) -> Option<f64> {
    s.lines()
        .find(|l| l.starts_with("some"))?
        .split_whitespace()
        .find_map(|kv| kv.strip_prefix("avg10="))?
        .parse()
        .ok()
        .map(round1)
}

pub struct Memory;

impl Provider for Memory {
    fn id(&self) -> &'static str {
        "memory"
    }

    #[cfg(target_os = "macos")]
    fn sample(&mut self) -> Option<serde_json::Value> {
        serde_json::to_value(crate::mac_stats::memory()?).ok()
    }

    #[cfg(not(target_os = "macos"))]
    fn sample(&mut self) -> Option<serde_json::Value> {
        let p = std::fs::read_to_string("/proc/pressure/memory")
            .ok()
            .and_then(|s| parse_pressure(&s));
        let m = parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?, p)?;
        serde_json::to_value(m).ok()
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEMINFO: &str = "MemTotal:       49071004 kB\nMemFree:        33977428 kB\nMemAvailable:   40081712 kB\nSwapTotal:      16777212 kB\nSwapFree:       16777000 kB\n";

    #[test]
    fn meminfo_fixture() {
        let m = parse_meminfo(MEMINFO, Some(0.5)).unwrap();
        assert_eq!(m.total_bytes, 49071004 * 1024);
        assert_eq!(m.used_bytes, (49071004 - 40081712) * 1024);
        assert_eq!(m.swap_used_bytes, 212 * 1024);
        assert_eq!(m.pressure, Some(0.5));
    }

    #[test]
    fn pressure_fixture() {
        let s = "some avg10=1.23 avg60=0.00 avg300=0.00 total=29\nfull avg10=0.00 avg60=0.00 avg300=0.00 total=19\n";
        assert_eq!(parse_pressure(s), Some(1.2));
        assert_eq!(parse_pressure(""), None);
    }
}
