//! Phase 7 gate (engine half): a 10,000-item folder lists + sorts fast; every destructive op is undoable or needs confirm.

use std::time::Instant;

use dp_files::ops::{Files, Op};
use dp_files::{list, sort, Error, SortKey};

fn files(d: &tempfile::TempDir) -> Files {
    Files::new(d.path().join("Trash"), Some(d.path().join("undo.json")))
}

fn go(f: &mut Files, op: Op) -> Result<(), Error> {
    f.run(op, &mut |_| true)
}

#[test]
fn ten_thousand_items_list_and_sort_quickly() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..10_000 {
        std::fs::write(d.path().join(format!("file{i}.txt")), [b'x'; 3]).unwrap();
    }
    let t = Instant::now();
    let mut v = list(d.path(), false).unwrap();
    sort(&mut v, SortKey::Name, false);
    sort(&mut v, SortKey::Size, true);
    sort(&mut v, SortKey::Name, false);
    let ms = t.elapsed().as_millis();
    assert_eq!(v.len(), 10_000);
    assert_eq!(v[2].name, "file2.txt");
    assert_eq!(v[9_999].name, "file9999.txt");
    // Debug build on a laptop: well under a second; release is ~10x faster (see docs/plan/files.md).
    assert!(ms < 1500, "list + 3 sorts took {ms} ms");
}

#[test]
fn every_destructive_op_can_be_undone_or_needs_confirm() {
    let d = tempfile::tempdir().unwrap();
    let p = |n: &str| d.path().join(n);
    std::fs::create_dir(p("a")).unwrap();
    std::fs::create_dir(p("b")).unwrap();
    std::fs::write(p("a/one.txt"), "1").unwrap();
    std::fs::write(p("a/two.txt"), "2").unwrap();
    std::fs::write(p("b/one.txt"), "other").unwrap();
    let mut f = files(&d);

    // Move with a clash gets a free name; undo puts it back.
    go(
        &mut f,
        Op::Move {
            from: vec![p("a/one.txt")],
            to_dir: p("b"),
        },
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(p("b/one (2).txt")).unwrap(), "1");
    assert_eq!(
        std::fs::read_to_string(p("b/one.txt")).unwrap(),
        "other",
        "never overwritten"
    );
    f.undo().unwrap();
    assert!(p("a/one.txt").exists() && !p("b/one (2).txt").exists());

    // Swap rename, then undo.
    let pairs = vec![
        (p("a/one.txt"), p("a/two.txt")),
        (p("a/two.txt"), p("a/one.txt")),
    ];
    go(&mut f, Op::Rename { pairs }).unwrap();
    assert_eq!(std::fs::read_to_string(p("a/one.txt")).unwrap(), "2");
    f.undo().unwrap();
    assert_eq!(std::fs::read_to_string(p("a/one.txt")).unwrap(), "1");

    // Trash a folder, undo restores it whole.
    go(
        &mut f,
        Op::Trash {
            paths: vec![p("a")],
        },
    )
    .unwrap();
    assert!(!p("a").exists());
    f.undo().unwrap();
    assert_eq!(std::fs::read_to_string(p("a/two.txt")).unwrap(), "2");

    // Copy, undo sends the copy to the trash (not deleted).
    go(
        &mut f,
        Op::Copy {
            from: vec![p("a")],
            to_dir: p("b"),
        },
    )
    .unwrap();
    assert!(p("b/a/one.txt").exists());
    f.undo().unwrap();
    assert!(!p("b/a").exists());
    assert!(dp_files::trash::list_in(&p("Trash"))
        .iter()
        .any(|t| t.original == p("b/a")));

    // New folder, undo removes it while empty.
    go(&mut f, Op::NewFolder { path: p("c") }).unwrap();
    assert!(matches!(
        go(&mut f, Op::NewFolder { path: p("c") }),
        Err(Error::Exists(_))
    ));
    f.undo().unwrap();
    assert!(!p("c").exists());

    // Permanent delete: refused unless confirmed; not undoable.
    assert!(matches!(
        go(
            &mut f,
            Op::Delete {
                paths: vec![p("b/one.txt")],
                confirmed: false
            }
        ),
        Err(Error::NeedsConfirm(_))
    ));
    assert!(p("b/one.txt").exists());
    go(
        &mut f,
        Op::Delete {
            paths: vec![p("b/one.txt")],
            confirmed: true,
        },
    )
    .unwrap();
    assert!(!p("b/one.txt").exists());
    assert!(matches!(f.undo(), Err(Error::NothingToUndo)));

    // Cannot move a folder into itself.
    assert!(
        go(
            &mut f,
            Op::Move {
                from: vec![p("a")],
                to_dir: d.path().to_path_buf()
            }
        )
        .is_ok(),
        "same place = no-op"
    );
    std::fs::create_dir(p("a/inner")).unwrap();
    assert!(go(
        &mut f,
        Op::Move {
            from: vec![p("a")],
            to_dir: p("a/inner")
        }
    )
    .is_err());
}

#[test]
fn undo_log_survives_a_restart() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("x"), "x").unwrap();
    {
        let mut f = files(&d);
        go(
            &mut f,
            Op::Trash {
                paths: vec![d.path().join("x")],
            },
        )
        .unwrap();
    }
    let mut again = files(&d);
    assert_eq!(
        again.last_undo().map(|u| u.describe()),
        Some("Trash of 1 item".into())
    );
    again.undo().unwrap();
    assert!(d.path().join("x").exists());
}
