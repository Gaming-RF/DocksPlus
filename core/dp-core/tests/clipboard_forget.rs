//! Integration: a forgotten clipboard secret leaves no trace in the data folder, and the folder's files are private.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use dp_core::Core;
use serde_json::{json, Value};

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

fn call(c: &Core, m: &str, a: Value) -> Value {
    serde_json::from_str(&c.call(m, &a.to_string()).unwrap()).unwrap()
}

fn add(c: &Core, text: &str) -> String {
    let a = json!({ "text": text, "files": [], "types": [], "source_app": "x" });
    let v = call(c, "clipboard.add", a);
    v["id"].as_str().unwrap().to_string()
}

fn holding(dir: &Path, needle: &str) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let b = std::fs::read(p).unwrap();
            b.windows(needle.len()).any(|w| w == needle.as_bytes())
        })
        .collect()
}

fn open(dir: &Path) -> Core {
    let c = Core::open(&dir.join("core.sqlite")).unwrap();
    call(&c, "module.set", json!({ "id": "clipboard", "on": true }));
    c
}

#[test]
fn forget_and_clear_wipe_the_disk() {
    let d = tempfile::tempdir().unwrap();
    let c = open(d.path());
    add(&c, "keep this one");
    let id = add(&c, TOKEN);
    assert!(!holding(d.path(), TOKEN).is_empty());
    call(&c, "clipboard.use", json!({ "id": id })); // rewrites the row
    call(&c, "clipboard.forget", json!({ "id": id }));
    assert_eq!(holding(d.path(), TOKEN), Vec::<PathBuf>::new());

    let long = "a long private note ".repeat(2000); // spills onto overflow pages
    add(&c, &long);
    assert!(!holding(d.path(), "long private").is_empty());
    call(&c, "clipboard.clear", json!({ "range": "all" }));
    assert_eq!(holding(d.path(), "long private"), Vec::<PathBuf>::new());
    drop(c);
    assert_eq!(holding(d.path(), TOKEN), Vec::<PathBuf>::new());
}

#[test]
fn rows_an_older_version_left_behind_are_wiped_once() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("core.sqlite");
    drop(open(d.path()));
    {
        let old = rusqlite::Connection::open(&db).unwrap();
        old.pragma_update(None, "secure_delete", "OFF").unwrap();
        old.execute_batch(&format!(
            "DELETE FROM kv WHERE key = 'store.wiped';
             INSERT INTO kv VALUES ('t', '{TOKEN}'); DELETE FROM kv WHERE key = 't';"
        ))
        .unwrap();
    }
    assert!(!holding(d.path(), TOKEN).is_empty(), "the setup leaves it");
    let _c = open(d.path());
    assert_eq!(holding(d.path(), TOKEN), Vec::<PathBuf>::new());
}

#[test]
fn files_are_for_this_user_only() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("dockplus");
    drop(open(&dir));
    // As an older version left them.
    for f in ["core.sqlite", "settings.toml"] {
        std::fs::set_permissions(dir.join(f), PermissionsExt::from_mode(0o644)).unwrap();
    }
    std::fs::create_dir_all(dir.join("clipboard")).unwrap();
    std::fs::set_permissions(dir.join("clipboard"), PermissionsExt::from_mode(0o755)).unwrap();
    let c = Core::open(&dir.join("core.sqlite")).unwrap();
    add(&c, "text");
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{} is {mode:o}", p.display());
    }
    let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}
