//! Search index: every path under the roots (skipping caches and build output), searched as you type by name.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Folders never worth indexing (still reachable by browsing).
pub const SKIP: &[&str] = &[
    "node_modules",
    "target",
    ".git",
    ".cache",
    "__pycache__",
    ".venv",
    ".gradle",
    ".cargo",
    ".rustup",
];

pub struct Index {
    /// (lowercase name, path) — names kept apart so a search scans one compact list.
    items: Vec<(String, PathBuf)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    pub score: u32,
}

impl Index {
    /// Walks the roots; hidden folders are skipped (hidden files are kept only at the top level).
    pub fn build(roots: &[PathBuf], stop: &AtomicBool) -> Index {
        let mut items = vec![];
        for root in roots {
            let walk = walkdir::WalkDir::new(root)
                .follow_links(false)
                .same_file_system(true)
                .into_iter()
                .filter_entry(|e| {
                    let n = e.file_name().to_string_lossy();
                    e.depth() == 0
                        || !(e.file_type().is_dir()
                            && (n.starts_with('.') || SKIP.contains(&n.as_ref())))
                });
            for e in walk.flatten() {
                if stop.load(Ordering::Relaxed) {
                    return Index { items };
                }
                if e.depth() == 0 {
                    continue;
                }
                items.push((
                    e.file_name().to_string_lossy().to_lowercase(),
                    e.into_path(),
                ));
            }
        }
        Index { items }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn add(&mut self, path: &Path) {
        if let Some(n) = path.file_name() {
            self.items
                .push((n.to_string_lossy().to_lowercase(), path.to_path_buf()));
        }
    }

    pub fn remove_under(&mut self, path: &Path) {
        self.items.retain(|(_, p)| !p.starts_with(path));
    }

    /// Best matches first: exact name, then name start, word start, anywhere, then letters in order.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let mut hits: Vec<Hit> = self
            .items
            .iter()
            .filter_map(|(name, path)| {
                let s = score(name, &q)?;
                // Shallower paths win ties: they are usually what people mean.
                let depth = path.components().count() as u32;
                Some(Hit {
                    path: path.clone(),
                    score: s * 100 - depth.min(99),
                })
            })
            .collect();
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));
        hits.truncate(limit);
        hits
    }
}

/// Pure: how well a lowercase name matches a lowercase query (None = no match).
pub fn score(name: &str, q: &str) -> Option<u32> {
    if name == q {
        return Some(100);
    }
    if name.starts_with(q) {
        return Some(80);
    }
    if let Some(i) = name.find(q) {
        let word = name[..i].ends_with(|c: char| !c.is_alphanumeric());
        return Some(if word { 60 } else { 40 });
    }
    let mut it = name.chars();
    q.chars().all(|c| it.any(|n| n == c)).then_some(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_and_skips() {
        let d = tempfile::tempdir().unwrap();
        for p in [
            "report.pdf",
            "old-report.txt",
            "notes/r_e_p_o_r_t.md",
            "node_modules/report.js",
            ".hidden/report",
        ] {
            let f = d.path().join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "").unwrap();
        }
        let idx = Index::build(&[d.path().to_path_buf()], &AtomicBool::new(false));
        let names: Vec<String> = idx
            .search("report", 10)
            .iter()
            .map(|h| h.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["report.pdf", "old-report.txt", "r_e_p_o_r_t.md"]);
        assert_eq!(score("readme.md", "rdm"), Some(10));
        assert_eq!(score("abc", "x"), None);
    }
}
