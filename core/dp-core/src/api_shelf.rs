//! API: shelf.* — files held for later (island Shelf tab, Dock); a list of paths in the kv table, newest first.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::{parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::folders::kind_of;
use crate::objects::clip_item::{kv_get, kv_set};

const KEY: &str = "shelf.items";
/// A shelf, not an archive: the oldest items fall off past this.
pub const MAX_ITEMS: usize = 50;

/// Matches `type.ShelfItem` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShelfItem {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub added_at_ms: i64,
}

#[derive(Deserialize)]
struct Paths {
    paths: Vec<String>,
}
#[derive(Deserialize)]
struct One {
    path: String,
}

fn load(st: &State) -> Result<Vec<ShelfItem>, Error> {
    Ok(kv_get(&st.store.db, KEY)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

/// Items whose file is gone are dropped when the shelf is read.
fn present(items: Vec<ShelfItem>) -> Vec<ShelfItem> {
    items
        .into_iter()
        .filter(|i| Path::new(&i.path).exists())
        .collect()
}

fn save(st: &State, items: &[ShelfItem]) -> Result<Outcome, Error> {
    kv_set(&st.store.db, KEY, Some(&serde_json::to_string(items)?))?;
    let v = to_json(&items);
    Ok(Outcome::with(
        v.clone(),
        vec![("shelf.changed", serde_json::json!({ "items": v }))],
    ))
}

fn item(path: &str, now: i64) -> Option<ShelfItem> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return None;
    }
    let meta = std::fs::metadata(p).ok()?;
    let name = p.file_name()?.to_string_lossy().into_owned();
    Some(ShelfItem {
        kind: if meta.is_dir() {
            "folder".into()
        } else {
            kind_of(&name).into()
        },
        name,
        path: path.into(),
        added_at_ms: now,
    })
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    match method {
        "shelf.list" => Ok(Outcome::reply(to_json(&present(load(st)?)))),
        "shelf.add" => {
            let a: Paths = parse(args)?;
            let mut items = present(load(st)?);
            for p in a.paths.iter().rev() {
                if let Some(new) = item(p, now) {
                    items.retain(|i| i.path != new.path);
                    items.insert(0, new);
                }
            }
            items.truncate(MAX_ITEMS);
            save(st, &items)
        }
        "shelf.remove" => {
            let a: One = parse(args)?;
            let mut items = present(load(st)?);
            items.retain(|i| i.path != a.path);
            save(st, &items)
        }
        "shelf.clear" => save(st, &[]),
        _ => Err(Error::UnknownMethod(method.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::dispatch as call;
    use serde_json::json;

    #[test]
    fn add_moves_to_top_skips_missing_and_removes() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.png");
        let b = dir.path().join("b.txt");
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"y").unwrap();
        let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
        let mut st = State::for_test();
        let paths = json!({ "paths": [a, b, "/nope/missing", "relative.txt"] });
        let out = call(&mut st, "shelf.add", paths, 1).unwrap();
        let names: Vec<_> = out
            .reply
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["name"].clone())
            .collect();
        assert_eq!(names, [json!("a.png"), json!("b.txt")]);
        assert_eq!(out.reply[0]["kind"], "image");
        assert_eq!(out.events[0].0, "shelf.changed");
        let out = call(&mut st, "shelf.add", json!({ "paths": [b] }), 2).unwrap();
        assert_eq!(out.reply[0]["name"], "b.txt");
        assert_eq!(out.reply.as_array().unwrap().len(), 2);
        let out = call(&mut st, "shelf.remove", json!({ "path": b }), 3).unwrap();
        assert_eq!(out.reply.as_array().unwrap().len(), 1);
        std::fs::remove_file(a.as_ref()).unwrap();
        let out = call(&mut st, "shelf.list", json!({}), 4).unwrap();
        assert!(
            out.reply.as_array().unwrap().is_empty(),
            "deleted files leave the shelf"
        );
    }
}
