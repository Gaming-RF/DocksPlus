//! Tools: Large Files (above a threshold) and Duplicates (same size, then same BLAKE3 of the start, then of everything).

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const HEAD: usize = 64 * 1024;

fn files(root: &Path, min_bytes: u64, stop: &AtomicBool) -> Vec<(PathBuf, u64)> {
    let walk = walkdir::WalkDir::new(root)
        .follow_links(false)
        .same_file_system(true)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || !(e.file_type().is_dir()
                    && crate::index::SKIP.contains(&e.file_name().to_string_lossy().as_ref()))
        });
    let mut out = vec![];
    for e in walk.flatten() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if !e.file_type().is_file() {
            continue;
        }
        if let Ok(m) = e.metadata() {
            if m.len() >= min_bytes {
                out.push((e.into_path(), m.len()));
            }
        }
    }
    out
}

/// Biggest first.
pub fn large_files(
    root: &Path,
    min_bytes: u64,
    limit: usize,
    stop: &AtomicBool,
) -> Vec<(PathBuf, u64)> {
    let mut v = files(root, min_bytes, stop);
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(limit);
    v
}

fn hash(path: &Path, limit: Option<usize>) -> Option<blake3::Hash> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = blake3::Hasher::new();
    match limit {
        Some(n) => {
            let mut buf = vec![0u8; n];
            let got = f.read(&mut buf).ok()?;
            h.update(&buf[..got]);
        }
        None => {
            std::io::copy(&mut f, &mut h).ok()?;
        }
    }
    Some(h.finalize())
}

/// Groups of identical files (each group sorted by path), biggest wasted space first. Empty files are ignored.
pub fn duplicates(root: &Path, min_bytes: u64, stop: &AtomicBool) -> Vec<(u64, Vec<PathBuf>)> {
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (p, n) in files(root, min_bytes.max(1), stop) {
        by_size.entry(n).or_default().push(p);
    }
    let mut groups = vec![];
    for (size, paths) in by_size.into_iter().filter(|(_, v)| v.len() > 1) {
        let mut by_head: HashMap<blake3::Hash, Vec<PathBuf>> = HashMap::new();
        for p in paths {
            if stop.load(Ordering::Relaxed) {
                return vec![];
            }
            if let Some(h) = hash(&p, Some(HEAD)) {
                by_head.entry(h).or_default().push(p);
            }
        }
        for (_, same_head) in by_head.into_iter().filter(|(_, v)| v.len() > 1) {
            let mut by_full: HashMap<blake3::Hash, Vec<PathBuf>> = HashMap::new();
            for p in same_head {
                // Files no bigger than the head were fully hashed already; hashing again is cheap and keeps this simple.
                if let Some(h) = hash(&p, None) {
                    by_full.entry(h).or_default().push(p);
                }
            }
            for (_, mut g) in by_full.into_iter().filter(|(_, v)| v.len() > 1) {
                g.sort();
                groups.push((size, g));
            }
        }
    }
    groups.sort_by(|a, b| {
        (b.0 * (b.1.len() as u64 - 1))
            .cmp(&(a.0 * (a.1.len() as u64 - 1)))
            .then_with(|| a.1.cmp(&b.1))
    });
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_large_files_and_true_duplicates() {
        let d = tempfile::tempdir().unwrap();
        let w = |n: &str, b: &[u8]| std::fs::write(d.path().join(n), b).unwrap();
        let mut big = vec![7u8; 100_000];
        w("a.bin", &big);
        w("b.bin", &big);
        big[99_999] = 8; // same size and head, different tail
        w("c.bin", &big);
        w("x.txt", b"hello");
        w("y.txt", b"hello");
        w("e1", b"");
        w("e2", b"");
        let stop = AtomicBool::new(false);
        let dupes = duplicates(d.path(), 0, &stop);
        assert_eq!(dupes.len(), 2);
        assert_eq!(dupes[0].0, 100_000);
        assert_eq!(dupes[0].1.len(), 2, "c.bin differs at the end");
        assert_eq!(dupes[1].1.len(), 2);
        let large = large_files(d.path(), 50_000, 10, &stop);
        assert_eq!(large.len(), 3);
    }
}
