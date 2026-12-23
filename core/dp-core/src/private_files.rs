//! Private files: DockPlus's own data (clipboard history, notes, settings) is readable by its user only.

use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// Creates `dir` (and missing parents) as 0700. A folder that already exists keeps its mode.
pub(crate) fn create_dir(dir: &Path) -> io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

/// Creates `path` as 0600 if it is missing; never truncates.
pub(crate) fn create(path: &Path) -> io::Result<()> {
    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)
        .map(|_| ())
}

/// Writes a new file as 0600, replacing `path`.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use io::Write;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    f.set_permissions(PermissionsExt::from_mode(0o600))?; // a leftover temp file keeps its old mode
    f.write_all(bytes)
}

/// Tightens a file or folder an older version left readable by others. Missing is fine; failure is only logged.
pub(crate) fn tighten(path: &Path) {
    let r = std::fs::metadata(path).and_then(|m| {
        let mode = m.permissions().mode();
        if mode & 0o077 == 0 {
            return Ok(());
        }
        std::fs::set_permissions(path, PermissionsExt::from_mode(mode & 0o700))
    });
    if let Err(e) = r {
        if e.kind() != io::ErrorKind::NotFound {
            eprintln!("dockplus: make {} private: {e}", path.display());
        }
    }
}
