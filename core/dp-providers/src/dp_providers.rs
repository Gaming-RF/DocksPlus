//! dp-providers: read-only data providers (catalog/providers.toml). Each one turns OS readings into a JSON sample.

pub mod ai_usage;
pub mod backups;
pub mod battery;
pub mod cpu;
pub mod devices;
pub mod devservers;
pub mod disk;
pub mod docker;
pub mod downloads;
mod job_output;
pub mod jobs;
#[cfg(target_os = "macos")]
mod mac_stats;
pub mod memory;
pub mod net;
pub mod processes;
mod rate;
pub mod sensors;
pub mod wifi;

use std::time::Duration;

/// One data source. The core's provider hub calls `sample` on its interval while someone watches.
pub trait Provider: Send {
    fn id(&self) -> &'static str;
    /// One reading, shaped like `type.<Id>Sample` in api/dockplus.api.toml.
    /// None = not ready (needs a second reading for a delta) or not available on this machine.
    fn sample(&mut self) -> Option<serde_json::Value>;
    /// Nobody watches any more: forget deltas so the next watcher starts clean.
    fn reset(&mut self);
}

/// Providers built so far. The catalog lists more; they arrive with the modules that use them.
pub const IMPLEMENTED: &[&str] = &[
    "cpu",
    "memory",
    "processes",
    "disk",
    "net",
    "battery",
    "devices",
    "downloads",
    "ai_usage",
    "sensors",
    "wifi",
    "devservers",
    "docker",
    "backups",
];

pub fn build(id: &str) -> Option<Box<dyn Provider>> {
    Some(match id {
        "cpu" => Box::new(cpu::Cpu::default()),
        "memory" => Box::new(memory::Memory),
        "processes" => Box::new(processes::Processes::default()),
        "disk" => Box::new(disk::Disk::default()),
        "net" => Box::new(net::Net::default()),
        "battery" => Box::new(battery::Battery),
        "devices" => Box::new(devices::Devices::default()),
        "ai_usage" => Box::new(ai_usage::AiUsage::default()),
        "sensors" => Box::new(sensors::Sensors),
        "wifi" => Box::new(wifi::Wifi::default()),
        "devservers" => Box::new(devservers::DevServers),
        "docker" => Box::new(docker::Docker),
        "backups" => Box::new(backups::Backups),
        "downloads" => Box::new(downloads::Downloads::default()),
        _ => return None,
    })
}

const CATALOG: &str = include_str!("../../../catalog/providers.toml");

/// Poll interval from the catalog; None for unknown or event-driven (interval = 0) providers.
pub fn interval(id: &str) -> Option<Duration> {
    let root: toml::Value = toml::from_str(CATALOG).ok()?;
    root.get("provider")?
        .as_array()?
        .iter()
        .find(|p| p.get("id").and_then(|v| v.as_str()) == Some(id))?
        .get("interval")?
        .as_integer()
        .filter(|s| *s > 0)
        .map(|s| Duration::from_secs(s as u64))
}

/// Round to one decimal: keeps samples small and stable.
pub(crate) fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_implemented_provider_is_in_the_catalog_and_builds() {
        for id in IMPLEMENTED {
            assert!(interval(id).is_some(), "{id} missing from catalog");
            assert_eq!(build(id).unwrap().id(), *id);
        }
        assert!(build("nope").is_none());
    }
}
