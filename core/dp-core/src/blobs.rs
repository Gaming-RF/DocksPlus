//! Blob store: clipboard images as content-addressed files (<hash>.png) in the data dir's clipboard/ folder.

use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::private_files;

pub(crate) fn write(dir: &Path, hash: &str, bytes: &[u8]) -> Result<PathBuf, Error> {
    private_files::create_dir(dir)?;
    let path = dir.join(format!("{hash}.png"));
    if !path.exists() {
        let tmp = dir.join(format!("{hash}.tmp"));
        private_files::write(&tmp, bytes)?;
        std::fs::rename(tmp, &path)?;
    }
    Ok(path)
}

/// Removes a blob, but only one inside `dir` (a row can never make us delete another file).
pub(crate) fn remove(dir: &Path, blob: &str) {
    let p = Path::new(blob);
    if p.parent() == Some(dir) {
        if let Err(e) = std::fs::remove_file(p) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("dockplus: remove blob {}: {e}", p.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_remove_only_inside() {
        let d = tempfile::tempdir().unwrap();
        let p = write(d.path(), "abc", b"png").unwrap();
        assert!(p.exists());
        let outside = tempfile::NamedTempFile::new().unwrap();
        remove(d.path(), outside.path().to_str().unwrap());
        assert!(outside.path().exists());
        remove(d.path(), p.to_str().unwrap());
        assert!(!p.exists());
    }
}
