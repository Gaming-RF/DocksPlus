//! Downloads provider: unfinished downloads (.part, .crdownload…) in the XDG download folder, for the download activity.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::Provider;

const PARTIAL: &[&str] = &["part", "crdownload", "download", "partial"];

/// Matches `type.Download` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Download {
    pub name: String,
    pub path: String,
    pub bytes: u64,
}

/// "film.mkv.part" -> "film.mkv"; None when it is not an unfinished download. Firefox's empty placeholder
/// (the final name, 0 bytes, beside its .part) is not one either.
pub fn finished_name(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    PARTIAL
        .contains(&ext.to_ascii_lowercase().as_str())
        .then_some(stem)
}

/// Unfinished downloads in `dir`, biggest first.
pub fn scan(dir: &Path) -> Vec<Download> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut out: Vec<Download> = rd
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            let name = finished_name(&file)?.to_string();
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            Some(Download {
                name,
                path: e.path().to_string_lossy().into_owned(),
                bytes: meta.len(),
            })
        })
        .collect();
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.name.cmp(&b.name)));
    out
}

pub struct Downloads {
    dir: PathBuf,
}

impl Default for Downloads {
    fn default() -> Self {
        Downloads {
            dir: dp_files::places::user_dir("DOWNLOAD", "Downloads"),
        }
    }
}

impl Provider for Downloads {
    fn id(&self) -> &'static str {
        "downloads"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "active": scan(&self.dir) }))
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_partial_files() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("big.iso.part"), vec![0u8; 10]).unwrap();
        std::fs::write(d.path().join("big.iso"), b"").unwrap();
        std::fs::write(d.path().join("song.mp3.crdownload"), b"x").unwrap();
        std::fs::write(d.path().join("done.pdf"), b"x").unwrap();
        let names: Vec<_> = scan(d.path())
            .into_iter()
            .map(|x| (x.name, x.bytes))
            .collect();
        assert_eq!(
            names,
            [("big.iso".to_string(), 10), ("song.mp3".to_string(), 1)]
        );
        assert_eq!(finished_name("a.PART"), Some("a"));
        assert_eq!(finished_name("noext"), None);
    }
}
