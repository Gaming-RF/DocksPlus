//! clipboard.list: newest first, or ranked search. Searches read only the searchable columns, then load the top hits whole.

use dp_clipboard::{search, Kind};
use serde::Deserialize;
use serde_json::Value;

use crate::api::to_json;
use crate::core::State;
use crate::error::Error;
use crate::objects::clip_item;

const DEFAULT_LIMIT: usize = 200;

#[derive(Deserialize)]
pub(crate) struct List {
    #[serde(default)]
    query: String,
    #[serde(default)]
    filter: String,
    #[serde(default)]
    limit: u32,
}

pub(crate) fn list(st: &State, a: List, now: i64) -> Result<Value, Error> {
    let (kind, pinned) = match a.filter.as_str() {
        "" | "all" => (None, false),
        "pinned" => (None, true),
        k => match Kind::parse(k) {
            Some(k) => (Some(k.as_str()), false),
            None => return Err(Error::BadArgs(format!("filter {k}"))),
        },
    };
    let limit = if a.limit == 0 {
        DEFAULT_LIMIT
    } else {
        a.limit as usize
    };
    let db = &st.store.db;
    if a.query.trim().is_empty() {
        return Ok(to_json(&clip_item::list(db, kind, pinned, limit)?));
    }
    let q = search::parse(&a.query, search::day_start(now));
    let mut hits: Vec<(f64, String)> = clip_item::search_rows(db, kind, pinned)?
        .into_iter()
        .filter_map(|r| {
            let doc = search::Doc {
                title: &r.title,
                text: &r.text,
                source_app: &r.source_app,
                files: &r.files,
                copied_at_ms: r.copied_at_ms,
            };
            search::score(&q, &doc).map(|s| (s, r.id))
        })
        .collect();
    // Best match first; equal scores keep newest first (rows come newest first; the sort is stable).
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let items = hits
        .into_iter()
        .take(limit)
        .map(|(_, id)| clip_item::get(db, &id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(to_json(&items))
}
