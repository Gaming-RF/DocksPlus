//! Sensors provider: temperatures (hottest per chip) and fan speeds from hwmon sysfs (/sys/class/hwmon).

use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::{round1, Provider};

const ROOT: &str = "/sys/class/hwmon";

/// Matches `type.Temp`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Temp {
    pub label: String,
    pub celsius: f64,
}

/// Matches `type.Fan`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fan {
    pub label: String,
    pub rpm: u32,
}

/// hwmon chip name -> what people call it.
pub fn chip_label(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    let pick = [
        (
            &["coretemp", "k10temp", "zenpower", "cpu_thermal", "cpu"][..],
            "CPU",
        ),
        (
            &["amdgpu", "nouveau", "radeon", "i915", "xe", "nvidia"],
            "GPU",
        ),
        (&["nvme", "drivetemp"], "SSD"),
        (&["iwlwifi", "ath", "mt7"], "Wi-Fi"),
        (&["acpitz", "pch_", "thinkpad", "dell_smm", "asus"], "Board"),
        (&["spd5118", "jc42"], "Memory"),
        (&["r8169", "igc", "e1000"], "Ethernet"),
    ];
    for (keys, label) in pick {
        if keys.iter().any(|k| n.starts_with(k)) {
            return label.into();
        }
    }
    name.into()
}

fn read_num(p: &Path) -> Option<f64> {
    fs::read_to_string(p).ok()?.trim().parse().ok()
}

/// One chip folder: (hottest temp °C, fans).
pub fn read_chip(dir: &Path) -> (Option<f64>, Vec<(String, u32)>) {
    let mut hottest: Option<f64> = None;
    let mut fans = vec![];
    let Ok(rd) = fs::read_dir(dir) else {
        return (None, fans);
    };
    for e in rd.flatten() {
        let f = e.file_name().to_string_lossy().into_owned();
        if f.starts_with("temp") && f.ends_with("_input") {
            if let Some(v) = read_num(&e.path())
                .map(|m| m / 1000.0)
                .filter(|c| *c > -40.0 && *c < 150.0)
            {
                hottest = Some(hottest.map_or(v, |h: f64| h.max(v)));
            }
        } else if f.starts_with("fan") && f.ends_with("_input") {
            let rpm = read_num(&e.path()).unwrap_or(0.0) as u32;
            let label = fs::read_to_string(dir.join(f.replace("_input", "_label")))
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|_| f.trim_end_matches("_input").replace("fan", "Fan "));
            if rpm > 0 {
                fans.push((label, rpm));
            }
        }
    }
    (hottest, fans)
}

pub struct Sensors;

impl Provider for Sensors {
    fn id(&self) -> &'static str {
        "sensors"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let mut temps: Vec<Temp> = vec![];
        let mut fans: Vec<Fan> = vec![];
        for e in fs::read_dir(ROOT).into_iter().flatten().flatten() {
            let name = fs::read_to_string(e.path().join("name")).unwrap_or_default();
            let label = chip_label(name.trim());
            let (hot, chip_fans) = read_chip(&e.path());
            if let Some(c) = hot {
                match temps.iter_mut().find(|t| t.label == label) {
                    Some(t) => t.celsius = t.celsius.max(round1(c)),
                    None => temps.push(Temp {
                        label,
                        celsius: round1(c),
                    }),
                }
            }
            fans.extend(chip_fans.into_iter().map(|(label, rpm)| Fan { label, rpm }));
        }
        temps.sort_by(|a, b| b.celsius.total_cmp(&a.celsius));
        Some(serde_json::json!({ "temps": temps, "fans": fans }))
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_chip_reading() {
        assert_eq!(chip_label("coretemp"), "CPU");
        assert_eq!(chip_label("nvme"), "SSD");
        assert_eq!(chip_label("mystery"), "mystery");
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("temp1_input"), "45000\n").unwrap();
        fs::write(d.path().join("temp2_input"), "61500\n").unwrap();
        fs::write(d.path().join("fan1_input"), "1200\n").unwrap();
        fs::write(d.path().join("fan2_input"), "0\n").unwrap();
        let (hot, fans) = read_chip(d.path());
        assert_eq!(hot, Some(61.5));
        assert_eq!(fans, [("Fan 1".to_string(), 1200)]);
    }
}
