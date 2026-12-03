//! Battery provider: the machine's own battery and AC power (Linux: /sys/class/power_supply). Accessories are skipped.

use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::{round1, Provider};

const ROOT: &str = "/sys/class/power_supply";

/// Matches `type.BatterySample` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BatterySample {
    /// false on desktops: the other fields are then zero / "unknown".
    pub present: bool,
    pub percent: f64,
    /// charging | discharging | full | not_charging | unknown
    pub state: String,
    pub on_ac: bool,
    /// Estimate from energy and power; null when the kernel gives no power reading.
    pub time_to_empty_s: Option<u64>,
    pub time_to_full_s: Option<u64>,
}

/// One power_supply folder, as name -> file contents (trimmed).
pub type Supply = Vec<(String, String)>;

fn get<'a>(s: &'a Supply, key: &str) -> Option<&'a str> {
    s.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn num(s: &Supply, key: &str) -> Option<f64> {
    get(s, key)?.parse().ok()
}

/// Pure: picks system batteries (scope != Device) and mains, and sums batteries.
pub fn parse(supplies: &[Supply]) -> BatterySample {
    let is_system = |s: &&Supply| get(s, "scope").is_none_or(|v| v != "Device");
    let bats: Vec<&Supply> = supplies
        .iter()
        .filter(|s| get(s, "type") == Some("Battery"))
        .filter(is_system)
        .collect();
    let on_ac = supplies
        .iter()
        .filter(|s| matches!(get(s, "type"), Some("Mains") | Some("USB")))
        .filter(is_system)
        .any(|s| get(s, "online") == Some("1"));
    if bats.is_empty() {
        return BatterySample {
            present: false,
            percent: 0.0,
            state: "unknown".into(),
            on_ac,
            time_to_empty_s: None,
            time_to_full_s: None,
        };
    }
    // Energy (µWh) or charge (µAh): whichever the kernel gives; same unit for now/full/rate.
    let pick = |s: &Supply, e: &str, c: &str| num(s, e).or_else(|| num(s, c));
    let sum = |e: &str, c: &str| -> Option<f64> { bats.iter().map(|s| pick(s, e, c)).sum() };
    let now = sum("energy_now", "charge_now");
    let full = sum("energy_full", "charge_full");
    let rate = sum("power_now", "current_now").filter(|r| *r > 0.0);
    let percent = match (now, full) {
        (Some(n), Some(f)) if f > 0.0 => n / f * 100.0,
        _ => bats.iter().filter_map(|s| num(s, "capacity")).sum::<f64>() / bats.len() as f64,
    };
    let states: Vec<&str> = bats.iter().filter_map(|s| get(s, "status")).collect();
    let state = if states.contains(&"Charging") {
        "charging"
    } else if states.contains(&"Discharging") {
        "discharging"
    } else if !states.is_empty() && states.iter().all(|s| *s == "Full") {
        "full"
    } else if states.contains(&"Not charging") {
        "not_charging"
    } else {
        "unknown"
    };
    let hours = |amount: f64| rate.map(|r| (amount / r * 3600.0) as u64);
    BatterySample {
        present: true,
        percent: round1(percent.clamp(0.0, 100.0)),
        state: state.into(),
        on_ac: on_ac || state == "charging",
        time_to_empty_s: (state == "discharging")
            .then(|| now.and_then(hours))
            .flatten(),
        time_to_full_s: (state == "charging")
            .then(|| now.zip(full).and_then(|(n, f)| hours(f - n)))
            .flatten(),
    }
}

const KEYS: &[&str] = &[
    "type",
    "scope",
    "status",
    "capacity",
    "online",
    "energy_now",
    "energy_full",
    "power_now",
    "charge_now",
    "charge_full",
    "current_now",
];

fn read_supply(dir: &Path) -> Supply {
    KEYS.iter()
        .filter_map(|k| {
            let v = fs::read_to_string(dir.join(k)).ok()?;
            Some((k.to_string(), v.trim().to_string()))
        })
        .collect()
}

#[derive(Default)]
pub struct Battery;

impl Provider for Battery {
    fn id(&self) -> &'static str {
        "battery"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let supplies: Vec<Supply> = fs::read_dir(ROOT)
            .map(|d| d.flatten().map(|e| read_supply(&e.path())).collect())
            .unwrap_or_default();
        serde_json::to_value(parse(&supplies)).ok()
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(pairs: &[(&str, &str)]) -> Supply {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn desktop_with_a_mouse_battery_has_no_battery() {
        let mouse = s(&[
            ("type", "Battery"),
            ("scope", "Device"),
            ("status", "Discharging"),
            ("capacity", "90"),
        ]);
        let b = parse(&[mouse]);
        assert!(!b.present);
        assert_eq!(b.state, "unknown");
    }

    #[test]
    fn laptop_charging_with_energy_and_power() {
        let bat = s(&[
            ("type", "Battery"),
            ("status", "Charging"),
            ("energy_now", "30000000"),
            ("energy_full", "60000000"),
            ("power_now", "15000000"),
        ]);
        let ac = s(&[("type", "Mains"), ("online", "1")]);
        let b = parse(&[bat, ac]);
        assert!(b.present && b.on_ac);
        assert_eq!(b.percent, 50.0);
        assert_eq!(b.state, "charging");
        assert_eq!(b.time_to_full_s, Some(7200));
        assert_eq!(b.time_to_empty_s, None);
    }

    #[test]
    fn discharging_from_capacity_only_has_no_estimate() {
        let bat = s(&[
            ("type", "Battery"),
            ("status", "Discharging"),
            ("capacity", "42"),
        ]);
        let b = parse(&[bat, s(&[("type", "Mains"), ("online", "0")])]);
        assert_eq!(
            (b.percent, b.state.as_str(), b.on_ac),
            (42.0, "discharging", false)
        );
        assert_eq!(b.time_to_empty_s, None);
    }

    #[test]
    fn two_batteries_sum() {
        let a = s(&[
            ("type", "Battery"),
            ("status", "Full"),
            ("energy_now", "10"),
            ("energy_full", "10"),
        ]);
        let b = s(&[
            ("type", "Battery"),
            ("status", "Full"),
            ("energy_now", "0"),
            ("energy_full", "10"),
        ]);
        let r = parse(&[a, b]);
        assert_eq!((r.percent, r.state.as_str()), (50.0, "full"));
    }
}
