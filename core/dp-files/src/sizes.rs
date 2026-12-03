//! Real folder sizes: a walk that stays on one disk and never follows links, cached until the folder changes.

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

/// Bytes on disk of everything under `dir` (hard links counted once); stops early (None) when `stop` is set.
pub fn folder_size(dir: &Path, stop: &AtomicBool) -> Option<u64> {
    let dev = dir.metadata().ok()?.dev();
    let mut seen = std::collections::HashSet::new();
    let mut total = 0u64;
    for e in walkdir::WalkDir::new(dir)
        .follow_links(false)
        .same_file_system(true)
        .into_iter()
        .flatten()
    {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let Ok(m) = e.metadata() else { continue };
        if m.dev() != dev || m.is_dir() {
            continue;
        }
        if m.nlink() > 1 && !seen.insert((m.dev(), m.ino())) {
            continue;
        }
        total += m.len();
    }
    Some(total)
}

/// Cache keyed by folder; an entry is good while the folder's own mtime is unchanged and it is younger than `max_age`.
/// (A change deep inside does not touch the top folder's mtime: `invalidate` is called from file monitors.)
pub struct SizeCache {
    map: HashMap<PathBuf, (SystemTime, SystemTime, u64)>,
    max_age: std::time::Duration,
}

impl SizeCache {
    pub fn new(max_age: std::time::Duration) -> Self {
        SizeCache {
            map: HashMap::new(),
            max_age,
        }
    }

    pub fn get(&self, dir: &Path) -> Option<u64> {
        let (mtime, at, size) = self.map.get(dir)?;
        let now_mtime = dir.metadata().and_then(|m| m.modified()).ok()?;
        (now_mtime == *mtime && at.elapsed().is_ok_and(|a| a < self.max_age)).then_some(*size)
    }

    pub fn put(&mut self, dir: &Path, size: u64) {
        if let Ok(m) = dir.metadata().and_then(|m| m.modified()) {
            self.map
                .insert(dir.to_path_buf(), (m, SystemTime::now(), size));
        }
    }

    /// Something under `path` changed: it and every cached folder above it are stale.
    pub fn invalidate(&mut self, path: &Path) {
        self.map.retain(|k, _| !path.starts_with(k));
    }

    /// Cached size, or a fresh walk (stored).
    pub fn size(&mut self, dir: &Path, stop: &AtomicBool) -> Option<u64> {
        if let Some(s) = self.get(dir) {
            return Some(s);
        }
        let s = folder_size(dir, stop)?;
        self.put(dir, s);
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_count_hard_links_once_and_cache() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("sub")).unwrap();
        std::fs::write(d.path().join("sub/a"), vec![0u8; 1000]).unwrap();
        std::fs::hard_link(d.path().join("sub/a"), d.path().join("b")).unwrap();
        std::fs::write(d.path().join("c"), vec![0u8; 24]).unwrap();
        std::os::unix::fs::symlink("/usr", d.path().join("link")).unwrap();
        let stop = AtomicBool::new(false);
        // 1000 (hard link counted once) + 24 + 4 (the link itself: its target path "/usr", not followed).
        assert_eq!(folder_size(d.path(), &stop), Some(1028));
        let mut c = SizeCache::new(std::time::Duration::from_secs(60));
        assert_eq!(c.size(d.path(), &stop), Some(1028));
        assert_eq!(c.get(d.path()), Some(1028));
        c.invalidate(&d.path().join("sub/a"));
        assert_eq!(c.get(d.path()), None);
        stop.store(true, Ordering::Relaxed);
        assert_eq!(folder_size(d.path(), &stop), None);
    }
}
