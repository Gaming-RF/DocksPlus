//! Folders (read-only): newest entries of one folder for dock folder tiles; "downloads" = the XDG download folder.

use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::error::Error;

/// Matches `type.FileEntry` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub modified_ms: i64,
    pub kind: &'static str,
    pub partial: bool,
}

const PARTIAL: &[&str] = &["part", "crdownload", "download", "partial"];

pub use dp_files::places::kind_of;

/// XDG_DOWNLOAD_DIR from user-dirs.dirs, else ~/Downloads.
pub fn downloads_dir() -> PathBuf {
    dp_files::places::user_dir("DOWNLOAD", "Downloads")
}

pub fn resolve(path: &str) -> PathBuf {
    if path == "downloads" {
        downloads_dir()
    } else {
        PathBuf::from(path)
    }
}

/// Newest first; hidden files skipped; `query` matches the name case-insensitively.
pub fn recent(path: &str, query: &str, limit: usize) -> Result<Vec<FileEntry>, Error> {
    let dir = resolve(path);
    if !dir.is_absolute() {
        return Err(Error::BadArgs(format!(
            "folder path must be absolute: {path}"
        )));
    }
    let q = query.to_lowercase();
    let mut out: Vec<FileEntry> = std::fs::read_dir(&dir)?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || (!q.is_empty() && !name.to_lowercase().contains(&q)) {
                return None;
            }
            let meta = e.metadata().ok()?;
            let modified_ms = meta
                .modified()
                .ok()?
                .duration_since(UNIX_EPOCH)
                .ok()?
                .as_millis() as i64;
            let ext = name
                .rsplit_once('.')
                .map(|(_, x)| x.to_ascii_lowercase())
                .unwrap_or_default();
            Some(FileEntry {
                kind: if meta.is_dir() {
                    "folder"
                } else {
                    kind_of(&name)
                },
                partial: meta.is_file() && PARTIAL.contains(&ext.as_str()),
                path: e.path().to_string_lossy().into_owned(),
                bytes: if meta.is_file() { meta.len() } else { 0 },
                modified_ms,
                name,
            })
        })
        .collect();
    out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then(a.name.cmp(&b.name)));
    out.truncate(limit.clamp(1, 500));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_come_from_dp_files() {
        assert_eq!(
            (kind_of("a.PNG"), kind_of("b.tar.gz"), kind_of("noext")),
            ("image", "archive", "other")
        );
    }

    #[test]
    fn lists_newest_first_with_partials_and_search() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        std::fs::write(p.join("old.pdf"), "x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(p.join("movie.mkv.crdownload"), "xx").unwrap();
        std::fs::write(p.join(".hidden"), "").unwrap();
        let all = recent(p.to_str().unwrap(), "", 10).unwrap();
        let names: Vec<_> = all.iter().map(|e| (e.name.as_str(), e.partial)).collect();
        assert_eq!(names, [("movie.mkv.crdownload", true), ("old.pdf", false)]);
        assert_eq!(recent(p.to_str().unwrap(), "OLD", 10).unwrap().len(), 1);
        assert!(recent("relative/path", "", 10).is_err());
    }
}
