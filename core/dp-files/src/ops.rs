//! File operations with an undo log: copy, move, rename (batch, swap-safe), trash, new folder; permanent delete needs confirm.
//! Nothing is ever overwritten: clashes get a free name ("photo (2).jpg").

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::trash::{self, Trashed};
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Op {
    Copy {
        from: Vec<PathBuf>,
        to_dir: PathBuf,
    },
    Move {
        from: Vec<PathBuf>,
        to_dir: PathBuf,
    },
    /// (from, to) pairs, as planned by `rename::plan`.
    Rename {
        pairs: Vec<(PathBuf, PathBuf)>,
    },
    Trash {
        paths: Vec<PathBuf>,
    },
    NewFolder {
        path: PathBuf,
    },
    /// Cannot be undone: refused unless confirmed.
    Delete {
        paths: Vec<PathBuf>,
        confirmed: bool,
    },
}

/// How to take an op back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Undo {
    Copied { created: Vec<PathBuf> },
    Moved { pairs: Vec<(PathBuf, PathBuf)> },
    Renamed { pairs: Vec<(PathBuf, PathBuf)> },
    Trashed { items: Vec<Trashed> },
    Made { path: PathBuf },
}

impl Undo {
    pub fn describe(&self) -> String {
        let n = |k: usize, what: &str| format!("{what} {k} item{}", if k == 1 { "" } else { "s" });
        match self {
            Undo::Copied { created } => n(created.len(), "Copy of"),
            Undo::Moved { pairs } => n(pairs.len(), "Move of"),
            Undo::Renamed { pairs } => n(pairs.len(), "Rename of"),
            Undo::Trashed { items } => n(items.len(), "Trash of"),
            Undo::Made { .. } => "New folder".into(),
        }
    }
}

/// Progress for the queue: items done of total; return false from the callback to stop after the current item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

const UNDO_KEPT: usize = 100;

pub struct Files {
    pub trash_root: PathBuf,
    undo: Vec<Undo>,
    log: Option<PathBuf>,
}

/// A free name in dir for `name`: name, "name (2).ext", "name (3).ext"…
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if first.symlink_metadata().is_err() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (2..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| p.symlink_metadata().is_err())
        .unwrap()
}

fn name_of(p: &Path) -> Result<String> {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| Error::Invalid(format!("no name: {}", p.display())))
}

impl Files {
    /// `log` = where the undo log is kept between runs (None in tests).
    pub fn new(trash_root: PathBuf, log: Option<PathBuf>) -> Self {
        let undo = log
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Files {
            trash_root,
            undo,
            log,
        }
    }

    pub fn last_undo(&self) -> Option<&Undo> {
        self.undo.last()
    }

    fn push(&mut self, u: Undo) {
        self.undo.push(u);
        if self.undo.len() > UNDO_KEPT {
            self.undo.remove(0);
        }
        self.save();
    }

    fn save(&self) {
        if let Some(p) = &self.log {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(p, serde_json::to_string(&self.undo).unwrap_or_default());
        }
    }

    /// Runs an op. On a partial failure the finished part is still undoable, and the error is returned.
    pub fn run(&mut self, op: Op, progress: &mut dyn FnMut(Progress) -> bool) -> Result<()> {
        match op {
            Op::Copy { from, to_dir } => {
                let mut created = vec![];
                let r = each(&from, progress, |p| {
                    let dest = free_name(&to_dir, &name_of(p)?);
                    if to_dir.starts_with(p) {
                        return Err(Error::Invalid(format!(
                            "cannot copy {} into itself",
                            p.display()
                        )));
                    }
                    trash::copy_tree(p, &dest)?;
                    created.push(dest);
                    Ok(())
                });
                if !created.is_empty() {
                    self.push(Undo::Copied { created });
                }
                r
            }
            Op::Move { from, to_dir } => {
                let mut pairs = vec![];
                let r = each(&from, progress, |p| {
                    if p.parent() == Some(to_dir.as_path()) {
                        return Ok(());
                    }
                    if to_dir.starts_with(p) {
                        return Err(Error::Invalid(format!(
                            "cannot move {} into itself",
                            p.display()
                        )));
                    }
                    let dest = free_name(&to_dir, &name_of(p)?);
                    move_path(p, &dest)?;
                    pairs.push((p.clone(), dest));
                    Ok(())
                });
                if !pairs.is_empty() {
                    self.push(Undo::Moved { pairs });
                }
                r
            }
            Op::Rename { pairs } => {
                rename_all(&pairs)?;
                self.push(Undo::Renamed { pairs });
                Ok(())
            }
            Op::Trash { paths } => {
                let mut items = vec![];
                let root = self.trash_root.clone();
                let r = each(&paths, progress, |p| {
                    items.push(trash::trash_in(&root, p)?);
                    Ok(())
                });
                if !items.is_empty() {
                    self.push(Undo::Trashed { items });
                }
                r
            }
            Op::NewFolder { path } => {
                std::fs::create_dir(&path).map_err(|e| match e.kind() {
                    std::io::ErrorKind::AlreadyExists => Error::Exists(path.display().to_string()),
                    _ => e.into(),
                })?;
                self.push(Undo::Made { path });
                Ok(())
            }
            Op::Delete { paths, confirmed } => {
                if !confirmed {
                    return Err(Error::NeedsConfirm(format!(
                        "{} item(s) will be deleted for good",
                        paths.len()
                    )));
                }
                each(&paths, progress, |p| trash::remove_tree(p))
            }
        }
    }

    /// Takes back the last op; returns what was undone.
    pub fn undo(&mut self) -> Result<String> {
        let u = self.undo.pop().ok_or(Error::NothingToUndo)?;
        let what = u.describe();
        let r = match &u {
            Undo::Copied { created } => {
                // Copies go to the trash, not deleted: undoing never destroys data.
                let root = self.trash_root.clone();
                created
                    .iter()
                    .try_for_each(|p| trash::trash_in(&root, p).map(|_| ()))
            }
            Undo::Moved { pairs } => pairs.iter().rev().try_for_each(|(from, to)| {
                if from.symlink_metadata().is_ok() {
                    return Err(Error::Exists(from.display().to_string()));
                }
                move_path(to, from)
            }),
            Undo::Renamed { pairs } => {
                let back: Vec<(PathBuf, PathBuf)> =
                    pairs.iter().map(|(a, b)| (b.clone(), a.clone())).collect();
                rename_all(&back)
            }
            Undo::Trashed { items } => items
                .iter()
                .try_for_each(|t| trash::restore_in(&self.trash_root, t)),
            Undo::Made { path } => std::fs::remove_dir(path)
                .map_err(|_| Error::Invalid(format!("{} is not empty any more", path.display()))),
        };
        match r {
            Ok(()) => {
                self.save();
                Ok(what)
            }
            Err(e) => {
                self.undo.push(u);
                Err(e)
            }
        }
    }
}

fn each(
    paths: &[PathBuf],
    progress: &mut dyn FnMut(Progress) -> bool,
    mut f: impl FnMut(&PathBuf) -> Result<()>,
) -> Result<()> {
    let total = paths.len();
    for (i, p) in paths.iter().enumerate() {
        f(p)?;
        if !progress(Progress { done: i + 1, total }) {
            break;
        }
    }
    Ok(())
}

fn move_path(from: &Path, to: &Path) -> Result<()> {
    if std::fs::rename(from, to).is_err() {
        trash::copy_tree(from, to)?;
        trash::remove_tree(from)?;
    }
    Ok(())
}

/// Renames in two steps through temporary names, so swaps and chains (a->b, b->a) work.
fn rename_all(pairs: &[(PathBuf, PathBuf)]) -> Result<()> {
    let sources: Vec<&PathBuf> = pairs.iter().map(|(a, _)| a).collect();
    for (_, to) in pairs {
        if to.symlink_metadata().is_ok() && !sources.contains(&to) {
            return Err(Error::Exists(to.display().to_string()));
        }
    }
    let temps: Vec<PathBuf> = pairs
        .iter()
        .enumerate()
        .map(|(i, (from, _))| from.with_file_name(format!(".dp-rename-{}-{i}", std::process::id())))
        .collect();
    for ((from, _), tmp) in pairs.iter().zip(&temps) {
        std::fs::rename(from, tmp)?;
    }
    for ((_, to), tmp) in pairs.iter().zip(&temps) {
        std::fs::rename(tmp, to)?;
    }
    Ok(())
}
