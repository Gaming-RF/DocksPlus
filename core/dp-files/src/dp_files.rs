//! dp-files: the Files engine. Listings and sorting here; sizes, search, tools, rename planning, ops + undo, trash in modules.

pub mod index;
pub mod ops;
pub mod places;
pub mod rename;
pub mod sizes;
pub mod tools;
pub mod trash;

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0} already exists")]
    Exists(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    /// Permanent deletes (and anything else that cannot be undone) need an explicit confirm.
    #[error("needs confirmation: {0}")]
    NeedsConfirm(String),
    #[error("nothing to undo")]
    NothingToUndo,
}

pub type Result<T> = std::result::Result<T, Error>;

/// One row of a listing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_link: bool,
    /// Files: their size. Folders: 0 until the size scanner fills it in.
    pub bytes: u64,
    pub modified_ms: i64,
    /// folder | image | video | audio | document | archive | code | other
    pub kind: &'static str,
    pub hidden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortKey {
    Name,
    Size,
    Kind,
    Modified,
}

fn entry(path: PathBuf, name: String, meta: &std::fs::Metadata, is_link: bool) -> Entry {
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    Entry {
        kind: if meta.is_dir() {
            "folder"
        } else {
            places::kind_of(&name)
        },
        hidden: name.starts_with('.'),
        bytes: if meta.is_file() { meta.len() } else { 0 },
        is_dir: meta.is_dir(),
        is_link,
        modified_ms,
        name,
        path,
    }
}

/// One entry for a path (follows links for type and size, like a file manager shows them).
pub fn stat(path: &Path) -> Result<Entry> {
    let is_link = path.symlink_metadata()?.file_type().is_symlink();
    let meta = std::fs::metadata(path).or_else(|_| path.symlink_metadata())?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    Ok(entry(path.to_path_buf(), name, &meta, is_link))
}

/// A folder's entries (unsorted). Unreadable entries are skipped, an unreadable folder is an error.
pub fn list(dir: &Path, show_hidden: bool) -> Result<Vec<Entry>> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let is_link = e.file_type().is_ok_and(|t| t.is_symlink());
        let meta = if is_link {
            std::fs::metadata(e.path()).or_else(|_| e.metadata())
        } else {
            e.metadata()
        };
        if let Ok(meta) = meta {
            out.push(entry(e.path(), name, &meta, is_link));
        }
    }
    Ok(out)
}

/// Natural name order ("file2" before "file10"), case-insensitive.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        s.push(c);
                        it.next();
                    }
                    s
                };
                let (n, m) = (take(&mut x), take(&mut y));
                let (n, m) = (n.trim_start_matches('0'), m.trim_start_matches('0'));
                let o = n.len().cmp(&m.len()).then_with(|| n.cmp(m));
                if o.is_ne() {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o.is_ne() {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Folders first, then by key; ties by name.
pub fn sort(entries: &mut [Entry], key: SortKey, descending: bool) {
    entries.sort_by(|a, b| {
        let by = match key {
            SortKey::Name => natural_cmp(&a.name, &b.name),
            SortKey::Size => a.bytes.cmp(&b.bytes),
            SortKey::Kind => a.kind.cmp(b.kind),
            SortKey::Modified => a.modified_ms.cmp(&b.modified_ms),
        };
        let by = if descending { by.reverse() } else { by };
        b.is_dir
            .cmp(&a.is_dir)
            .then(by)
            .then_with(|| natural_cmp(&a.name, &b.name))
    });
}

/// "1.2 MB" (decimal units, like GNOME).
pub fn human_bytes(b: u64) -> String {
    const UNITS: [&str; 5] = ["kB", "MB", "GB", "TB", "PB"];
    if b < 1000 {
        return format!("{b} bytes");
    }
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITS.len() {
        v /= 1000.0;
        u += 1;
    }
    format!("{v:.1} {}", UNITS[u - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_and_bytes() {
        let mut v = vec!["file10", "File2", "file1", "a", "file02b"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["a", "file1", "File2", "file02b", "file10"]);
        assert_eq!(human_bytes(999), "999 bytes");
        assert_eq!(human_bytes(1_500_000), "1.5 MB");
    }
}
