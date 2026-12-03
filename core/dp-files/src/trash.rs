//! XDG trash (home trash, freedesktop.org Trash spec 1.0): move in with a .trashinfo, restore, list. Other disks are copied in.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Error, Result};

/// $XDG_DATA_HOME/Trash (or a test root).
pub fn home_trash() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::places::home().join(".local/share"));
    data.join("Trash")
}

/// Percent-encodes a path for the trashinfo Path= line (bytes outside unreserved + '/').
fn encode(p: &Path) -> String {
    let mut s = String::new();
    for b in p.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                s.push(b as char)
            }
            _ => s.push_str(&format!("%{b:02X}")),
        }
    }
    s
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Local time as YYYY-MM-DDThh:mm:ss (UTC here; the spec allows local time without zone).
fn stamp() -> String {
    let s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let days = s.div_euclid(86_400);
    let secs = s.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// Where a trashed item lives: its name in Trash/files (and Trash/info/<name>.trashinfo).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Trashed {
    pub original: PathBuf,
    pub name: String,
}

/// Copies a file or folder tree (no links followed); used across disks.
pub fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let meta = from.symlink_metadata()?;
    if meta.file_type().is_symlink() {
        std::os::unix::fs::symlink(std::fs::read_link(from)?, to)?;
    } else if meta.is_dir() {
        std::fs::create_dir(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        std::fs::set_permissions(to, meta.permissions())?;
    } else {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

pub fn remove_tree(p: &Path) -> Result<()> {
    if p.symlink_metadata()?.is_dir() {
        std::fs::remove_dir_all(p)?;
    } else {
        std::fs::remove_file(p)?;
    }
    Ok(())
}

/// Moves a path to the trash at `root` (home_trash() in the app). Same disk: rename; else copy then remove.
pub fn trash_in(root: &Path, path: &Path) -> Result<Trashed> {
    let original = std::path::absolute(path)?;
    if original.symlink_metadata().is_err() {
        return Err(Error::NotFound(original.display().to_string()));
    }
    let (files, info) = (root.join("files"), root.join("info"));
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&info)?;
    let base = original
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "item".into());
    // Claim a unique name by creating its .trashinfo exclusively (the spec's atomic step).
    let mut n = 1;
    let (name, mut f) = loop {
        let name = if n == 1 {
            base.clone()
        } else {
            format!("{base}.{n}")
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(info.join(format!("{name}.trashinfo")))
        {
            Ok(f) => break (name, f),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e.into()),
        }
    };
    use std::io::Write;
    write!(
        f,
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        encode(&original),
        stamp()
    )?;
    let dest = files.join(&name);
    if std::fs::rename(&original, &dest).is_err() {
        let done = copy_tree(&original, &dest).and_then(|_| remove_tree(&original));
        if let Err(e) = done {
            let _ = remove_tree(&dest);
            let _ = std::fs::remove_file(info.join(format!("{name}.trashinfo")));
            return Err(e);
        }
    }
    Ok(Trashed { original, name })
}

/// Puts a trashed item back where it was (fails if something now sits there).
pub fn restore_in(root: &Path, t: &Trashed) -> Result<()> {
    if t.original.symlink_metadata().is_ok() {
        return Err(Error::Exists(t.original.display().to_string()));
    }
    if let Some(parent) = t.original.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let src = root.join("files").join(&t.name);
    if std::fs::rename(&src, &t.original).is_err() {
        copy_tree(&src, &t.original)?;
        remove_tree(&src)?;
    }
    std::fs::remove_file(root.join("info").join(format!("{}.trashinfo", t.name)))?;
    Ok(())
}

/// Everything in the trash (from the info files).
pub fn list_in(root: &Path) -> Vec<Trashed> {
    let Ok(rd) = std::fs::read_dir(root.join("info")) else {
        return vec![];
    };
    rd.flatten()
        .filter_map(|e| {
            let name = e
                .file_name()
                .to_string_lossy()
                .strip_suffix(".trashinfo")?
                .to_string();
            let body = std::fs::read_to_string(e.path()).ok()?;
            let path = body.lines().find_map(|l| l.strip_prefix("Path="))?;
            Some(Trashed {
                original: PathBuf::from(decode(path)),
                name,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_restore_round_trip_with_name_clash() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("Trash");
        let a = d.path().join("my file %.txt");
        std::fs::write(&a, "one").unwrap();
        let t1 = trash_in(&root, &a).unwrap();
        std::fs::write(&a, "two").unwrap();
        let t2 = trash_in(&root, &a).unwrap();
        assert_eq!(t1.name, "my file %.txt");
        assert_eq!(t2.name, "my file %.txt.2");
        assert!(!a.exists());
        let listed = list_in(&root);
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().all(|t| t.original == a), "{listed:?}");
        restore_in(&root, &t2).unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "two");
        assert!(restore_in(&root, &t1).is_err(), "never overwrites");
        let info = std::fs::read_to_string(root.join("info/my file %.txt.trashinfo")).unwrap();
        assert!(info.contains("my%20file%20%25.txt"), "{info}");
    }
}
