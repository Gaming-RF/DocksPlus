//! Meters: what each system applet shows in the panel and its popup (overview, cpu, memory here; disk, network in meters_io.rs). Pure.

use dp_client::{CpuSample, DiskSample, Event, MemorySample, NetSample, Proc, ProcessesSample};

use crate::units::{bytes, pct, share};

/// Latest provider samples this applet has seen.
#[derive(Debug, Default, Clone)]
pub struct Samples {
    pub cpu: Option<CpuSample>,
    pub memory: Option<MemorySample>,
    pub disk: Option<DiskSample>,
    pub net: Option<NetSample>,
    pub processes: Option<ProcessesSample>,
}

impl Samples {
    /// Keeps provider samples; returns false for other events.
    pub fn take(&mut self, ev: Event) -> bool {
        match ev {
            Event::ProviderCpu(s) => self.cpu = Some(s),
            Event::ProviderMemory(s) => self.memory = Some(s),
            Event::ProviderDisk(s) => self.disk = Some(s),
            Event::ProviderNet(s) => self.net = Some(s),
            Event::ProviderProcesses(s) => self.processes = Some(s),
            _ => return false,
        }
        true
    }

    fn mem_pct(&self) -> Option<f64> {
        self.memory
            .as_ref()
            .map(|m| share(m.used_bytes, m.total_bytes))
    }

    pub fn root(&self) -> Option<&dp_client::Volume> {
        self.disk.as_ref()?.volumes.first()
    }
}

/// One popup line; the applet turns these into widgets.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Heading(String),
    Pair(String, String),
    /// Label and 0–100 fill.
    Bar(String, f32),
    Proc(String, String),
    Note(String),
}

/// One panel item from catalog/menubar.toml.
pub trait Meter: Default + 'static {
    const APP_ID: &'static str;
    /// Catalog id (also the applet's argv[1]).
    const ID: &'static str;
    const ICON: &'static str;
    /// Providers watched while the applet runs.
    const WATCH: &'static [&'static str];
    /// Extra providers watched only while the popup is open.
    const POPUP_WATCH: &'static [&'static str] = &[];
    fn panel(s: &Samples) -> String;
    fn popup(s: &Samples) -> Vec<Line>;
}

pub const WAIT: &str = "…";

fn procs(lines: &mut Vec<Line>, title: &str, list: Option<&Vec<Proc>>, by_cpu: bool) {
    lines.push(Line::Heading(title.into()));
    match list {
        Some(l) => lines.extend(l.iter().map(|p| {
            let v = if by_cpu {
                format!("{:.1}%", p.cpu)
            } else {
                bytes(p.memory_bytes)
            };
            Line::Proc(p.name.clone(), v)
        })),
        None => lines.push(Line::Note(WAIT.into())),
    }
}

#[derive(Default)]
pub struct Overview;
impl Meter for Overview {
    const APP_ID: &'static str = "io.github.gaming_rf.DockPlus.Overview";
    const ID: &'static str = "overview";
    const ICON: &'static str = "view-grid-symbolic";
    const WATCH: &'static [&'static str] = &["cpu", "memory", "disk"];
    fn panel(s: &Samples) -> String {
        let c = s.cpu.as_ref().map_or(WAIT.into(), |c| pct(c.usage));
        let m = s.mem_pct().map_or(WAIT.into(), pct);
        format!("{c} {m}")
    }
    fn popup(s: &Samples) -> Vec<Line> {
        let mut l = vec![Line::Heading("Overview".into())];
        if let Some(c) = &s.cpu {
            l.push(Line::Bar(
                format!("CPU {}", pct(c.usage).trim()),
                c.usage as f32,
            ));
        }
        if let Some(m) = &s.memory {
            let p = share(m.used_bytes, m.total_bytes);
            l.push(Line::Bar(
                format!("Memory {} of {}", bytes(m.used_bytes), bytes(m.total_bytes)),
                p as f32,
            ));
        }
        if let Some(v) = s.root() {
            let used = v.total_bytes - v.free_bytes;
            l.push(Line::Bar(
                format!("Disk {} free", bytes(v.free_bytes)),
                share(used, v.total_bytes) as f32,
            ));
        }
        l
    }
}

#[derive(Default)]
pub struct Cpu;
impl Meter for Cpu {
    const APP_ID: &'static str = "io.github.gaming_rf.DockPlus.Cpu";
    const ID: &'static str = "cpu";
    const ICON: &'static str = "utilities-system-monitor-symbolic";
    const WATCH: &'static [&'static str] = &["cpu"];
    const POPUP_WATCH: &'static [&'static str] = &["processes"];
    fn panel(s: &Samples) -> String {
        s.cpu.as_ref().map_or(WAIT.into(), |c| pct(c.usage))
    }
    fn popup(s: &Samples) -> Vec<Line> {
        let mut l = vec![Line::Heading("CPU".into())];
        match &s.cpu {
            Some(c) => {
                l.push(Line::Pair("Usage".into(), format!("{:.1}%", c.usage)));
                l.push(Line::Pair("Load (1 min)".into(), format!("{:.2}", c.load1)));
                l.extend(
                    c.cores
                        .iter()
                        .enumerate()
                        .map(|(i, u)| Line::Bar(format!("Core {i}"), *u as f32)),
                );
            }
            None => l.push(Line::Note(WAIT.into())),
        }
        procs(
            &mut l,
            "Top processes",
            s.processes.as_ref().map(|p| &p.top_cpu),
            true,
        );
        l
    }
}

#[derive(Default)]
pub struct Memory;
impl Meter for Memory {
    const APP_ID: &'static str = "io.github.gaming_rf.DockPlus.Memory";
    const ID: &'static str = "memory";
    const ICON: &'static str = "media-flash-symbolic";
    const WATCH: &'static [&'static str] = &["memory"];
    const POPUP_WATCH: &'static [&'static str] = &["processes"];
    fn panel(s: &Samples) -> String {
        s.mem_pct().map_or(WAIT.into(), pct)
    }
    fn popup(s: &Samples) -> Vec<Line> {
        let mut l = vec![Line::Heading("Memory".into())];
        match &s.memory {
            Some(m) => {
                l.push(Line::Bar(
                    format!("Used {} of {}", bytes(m.used_bytes), bytes(m.total_bytes)),
                    share(m.used_bytes, m.total_bytes) as f32,
                ));
                l.push(Line::Pair("Available".into(), bytes(m.available_bytes)));
                if m.swap_total_bytes > 0 {
                    l.push(Line::Pair(
                        "Swap".into(),
                        format!(
                            "{} of {}",
                            bytes(m.swap_used_bytes),
                            bytes(m.swap_total_bytes)
                        ),
                    ));
                }
                if let Some(p) = m.pressure {
                    l.push(Line::Pair("Pressure (10 s)".into(), format!("{p:.1}%")));
                }
            }
            None => l.push(Line::Note(WAIT.into())),
        }
        procs(
            &mut l,
            "Top processes",
            s.processes.as_ref().map(|p| &p.top_memory),
            false,
        );
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meters_io::Disk;

    fn samples() -> Samples {
        Samples {
            cpu: Some(CpuSample {
                usage: 23.4,
                cores: vec![10.0, 36.0],
                load1: 1.25,
            }),
            memory: Some(MemorySample {
                total_bytes: 16 << 30,
                used_bytes: 4 << 30,
                available_bytes: 12 << 30,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
                pressure: None,
            }),
            ..Default::default()
        }
    }

    #[test]
    fn panel_figures() {
        let s = samples();
        assert_eq!(Cpu::panel(&s), "23%");
        assert_eq!(Memory::panel(&s), "25%");
        assert_eq!(Overview::panel(&s), "23% 25%");
        assert_eq!(Disk::panel(&s), WAIT);
    }

    #[test]
    fn popups_list_cores_and_wait_for_processes() {
        let l = Cpu::popup(&samples());
        assert!(l.contains(&Line::Bar("Core 1".into(), 36.0)));
        assert_eq!(l.last(), Some(&Line::Note(WAIT.into())));
        assert!(!Memory::popup(&samples())
            .iter()
            .any(|x| matches!(x, Line::Pair(k, _) if k == "Swap")));
    }
}
