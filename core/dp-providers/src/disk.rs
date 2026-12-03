//! Disk provider: free space per real volume and total read/write speed (Linux: /proc/self/mounts + statvfs, /proc/diskstats).

use std::collections::BTreeSet;
use std::time::Instant;

use serde::Serialize;

use crate::rate::Rate;
use crate::Provider;

/// Matches `type.Volume` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Volume {
    pub mount: String,
    pub device: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

/// Matches `type.DiskSample`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiskSample {
    /// "/" first, then by mount point.
    pub volumes: Vec<Volume>,
    pub read_bps: u64,
    pub write_bps: u64,
}

const SKIP_FS: &[&str] = &["squashfs", "overlay", "tmpfs", "devtmpfs", "iso9660"];

/// Real volumes from `/proc/self/mounts`: block devices, no snaps/loops, one entry per device.
pub fn parse_mounts(s: &str) -> Vec<(String, String)> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<(String, String)> = s
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (dev, mount, fs) = (f.next()?, f.next()?, f.next()?);
            let ok =
                dev.starts_with("/dev/") && !dev.starts_with("/dev/loop") && !SKIP_FS.contains(&fs);
            (ok && seen.insert(dev.to_string())).then(|| (unescape(mount), dev.to_string()))
        })
        .collect();
    out.sort_by_key(|(m, _)| (m != "/", m.clone()));
    out
}

/// Mount points escape spaces etc. as octal (`\040`).
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\'
            && i + 3 < b.len()
            && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c))
        {
            out.push((b[i + 1] - b'0') * 64 + (b[i + 2] - b'0') * 8 + (b[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whole-disk names worth counting (partitions and virtual devices would double count).
pub fn is_physical_disk(name: &str) -> bool {
    !["loop", "ram", "zram", "dm-", "md", "sr", "fd"]
        .iter()
        .any(|p| name.starts_with(p))
}

/// `/proc/diskstats` -> total (sectors read, sectors written) over `disks`. Sectors are always 512 bytes here.
pub fn parse_diskstats(s: &str, disks: &dyn Fn(&str) -> bool) -> (u64, u64) {
    s.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let name = *f.get(2)?;
            if !disks(name) {
                return None;
            }
            Some((f.get(5)?.parse().ok()?, f.get(9)?.parse().ok()?))
        })
        .fold((0, 0), |(r, w), (a, b): (u64, u64)| (r + a, w + b))
}

fn statvfs(mount: &str) -> Option<(u64, u64)> {
    let c = std::ffi::CString::new(mount).ok()?;
    // SAFETY: zeroed statvfs is a valid out-param; c is a valid NUL-terminated path.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let f = st.f_frsize as u64;
    Some((st.f_blocks as u64 * f, st.f_bavail as u64 * f))
}

#[derive(Default)]
pub struct Disk {
    rate: Rate,
}

impl Provider for Disk {
    fn id(&self) -> &'static str {
        "disk"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let mounts = parse_mounts(&std::fs::read_to_string("/proc/self/mounts").ok()?);
        let volumes = mounts
            .into_iter()
            .filter_map(|(mount, device)| {
                let (total, free) = statvfs(&mount)?;
                (total > 0).then_some(Volume {
                    mount,
                    device,
                    total_bytes: total,
                    free_bytes: free,
                })
            })
            .collect();
        let whole =
            |n: &str| is_physical_disk(n) && std::path::Path::new("/sys/block").join(n).exists();
        let (r, w) = std::fs::read_to_string("/proc/diskstats")
            .map(|s| parse_diskstats(&s, &whole))
            .unwrap_or((0, 0));
        let bps = self.rate.per_sec(Instant::now(), vec![r * 512, w * 512]);
        serde_json::to_value(DiskSample {
            volumes,
            read_bps: bps[0],
            write_bps: bps[1],
        })
        .ok()
    }

    fn reset(&mut self) {
        self.rate.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mounts_fixture() {
        let s = "/dev/nvme0n1p2 /home ext4 rw 0 0\n/dev/nvme0n1p3 / ext4 rw 0 0\n/dev/loop0 /snap/x squashfs ro 0 0\ntmpfs /run tmpfs rw 0 0\n/dev/nvme0n1p3 /var/lib/docker ext4 rw 0 0\n/dev/sda1 /media/My\\040Disk vfat rw 0 0\n";
        let m = parse_mounts(s);
        let mounts: Vec<&str> = m.iter().map(|(a, _)| a.as_str()).collect();
        assert_eq!(mounts, vec!["/", "/home", "/media/My Disk"]);
    }

    #[test]
    fn diskstats_fixture() {
        let s = "   7       0 loop0 9 0 99 0 0 0 99 0 0 0 0\n 259       0 nvme0n1 10 0 1000 0 5 0 2000 0 0 0 0\n 259       1 nvme0n1p1 10 0 1000 0 5 0 2000 0 0 0 0\n";
        let disks = |n: &str| n == "nvme0n1" || n == "loop0";
        assert_eq!(
            parse_diskstats(s, &|n| disks(n) && is_physical_disk(n)),
            (1000, 2000)
        );
    }
}
