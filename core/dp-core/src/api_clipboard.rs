//! API: clipboard.* and pinboard.* — capture (via dp-clipboard's judge), history, search, pins, transforms.

use base64::Engine;
use dp_clipboard::{search, transforms, Capture, Kind, Verdict};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{ok, parse, to_json, Events, Outcome};
use crate::blobs;
use crate::core::State;
use crate::error::Error;
use crate::objects::clip_item::{self, ClipItem};
use crate::objects::pinboard::{self, Pinboard};

const PAUSE_KEY: &str = "clipboard.paused_until_ms";
const DAY_MS: i64 = 86_400_000;
const DEFAULT_LIMIT: usize = 200;
const MAX_HTML: usize = 1024 * 1024;

#[derive(Deserialize)]
struct Add {
    text: Option<String>,
    #[serde(default)]
    files: Vec<String>,
    image_png_b64: Option<String>,
    html: Option<String>,
    #[serde(default)]
    types: Vec<String>,
    source_app: String,
}

#[derive(Deserialize)]
struct List {
    #[serde(default)]
    query: String,
    #[serde(default)]
    filter: String,
    #[serde(default)]
    limit: u32,
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

#[derive(Deserialize)]
struct Pin {
    id: String,
    pinboard: Option<String>,
}

#[derive(Deserialize)]
struct Clear {
    range: String,
}

#[derive(Deserialize)]
struct Pause {
    until_ms: Option<i64>,
}

#[derive(Deserialize)]
struct Apply {
    id: String,
    transform: String,
}

#[derive(Deserialize)]
struct NewBoard {
    name: String,
    colour: String,
    symbol: String,
}

fn paused_until(st: &State, now: i64) -> Result<Option<i64>, Error> {
    Ok(clip_item::kv_get(&st.store.db, PAUSE_KEY)?
        .and_then(|v| v.parse().ok())
        .filter(|t: &i64| *t > now))
}

fn state(st: &State, now: i64) -> Result<Value, Error> {
    Ok(
        json!({ "paused_until_ms": paused_until(st, now)?, "count": clip_item::count(&st.store.db)? }),
    )
}

/// Deletes rows' blobs and turns them into clipboard.removed events.
fn removed(st: &State, gone: Vec<(String, Option<String>)>) -> Events {
    gone.into_iter()
        .map(|(id, blob)| {
            if let Some(b) = blob {
                blobs::remove(&st.blob_dir, &b);
            }
            ("clipboard.removed", json!({ "id": id }))
        })
        .collect()
}

/// Retention from settings + expired secrets. Returns removal events.
pub(crate) fn prune(st: &mut State, now: i64) -> Result<Events, Error> {
    let c = &st.settings.clipboard;
    let min = (c.keep_days > 0).then(|| now - c.keep_days as i64 * DAY_MS);
    let max = (c.max_items > 0).then_some(c.max_items);
    let gone = clip_item::prune(&st.store.db, now, min, max)?;
    Ok(removed(st, gone))
}

/// Expired secrets only (scheduler), plus the next expiry.
pub(crate) fn expire(st: &mut State, now: i64) -> Result<(Events, Option<i64>), Error> {
    let gone = clip_item::delete_where(
        &st.store.db,
        "expires_at_ms IS NOT NULL AND expires_at_ms <= ?1",
        rusqlite::params![now],
    )?;
    Ok((removed(st, gone), clip_item::next_expiry(&st.store.db)?))
}

fn add(st: &mut State, a: Add, now: i64) -> Result<Outcome, Error> {
    let skip = || Ok(Outcome::reply(Value::Null));
    if !st.settings.module_on("clipboard") || paused_until(st, now)?.is_some() {
        return skip();
    }
    let image = match &a.image_png_b64 {
        Some(b) => Some(
            base64::engine::general_purpose::STANDARD
                .decode(b)
                .map_err(|e| Error::BadArgs(format!("image_png_b64: {e}")))?,
        ),
        None => None,
    };
    if image
        .as_ref()
        .is_some_and(|i| i.len() > dp_clipboard::MAX_BLOB_BYTES)
    {
        return skip();
    }
    let text = a.text.as_deref().map(dp_clipboard::clamp_text);
    let cap = Capture {
        text,
        files: &a.files,
        has_image: image.is_some(),
        types: &a.types,
        source_app: &a.source_app,
    };
    let Verdict::Keep {
        kind,
        title,
        secret,
    } = dp_clipboard::judge(&cap)
    else {
        return skip(); // never log the content, only that something was dropped
    };
    let text = if kind == Kind::Image {
        ""
    } else {
        text.unwrap_or("")
    };
    let files_joined = a.files.join("\n");
    let hash = dp_clipboard::digest(&[
        kind.as_str().as_bytes(),
        text.as_bytes(),
        files_joined.as_bytes(),
        image.as_deref().unwrap_or(&[]),
    ]);
    let expires = secret.map(|_| now + dp_clipboard::SECRET_TTL_MS);
    let db = &st.store.db;
    let item = if let Some(id) = clip_item::by_hash(db, &hash)? {
        clip_item::touch(db, &id, now, Some(&a.source_app), expires)?
    } else {
        let (blob, (width, height)) = match &image {
            Some(bytes) => (
                Some(
                    blobs::write(&st.blob_dir, &hash, bytes)?
                        .to_string_lossy()
                        .into_owned(),
                ),
                dp_clipboard::png_size(bytes).unwrap_or((0, 0)),
            ),
            None => (None, (0, 0)),
        };
        let item = ClipItem {
            id: st.new_id("c", now),
            kind: kind.as_str().into(),
            title,
            text: text.to_string(),
            bytes: image
                .as_ref()
                .map_or(text.len() + files_joined.len(), Vec::len) as u64,
            files: a.files,
            blob,
            width,
            height,
            source_app: a.source_app,
            copied_at_ms: now,
            pinboard: None,
            secret: secret.map(|s| s.as_str().to_string()),
            expires_at_ms: expires,
            // Rich text only for plain copies (never for secrets) and only while it is a sensible size.
            html: a.html.filter(|h| {
                secret.is_none() && kind != Kind::Image && !h.is_empty() && h.len() <= MAX_HTML
            }),
        };
        clip_item::insert(&st.store.db, &item, &hash)?;
        item
    };
    let mut events = prune(st, now)?;
    let v = to_json(&item);
    events.push(("clipboard.added", v.clone()));
    let out = Outcome::with(v, events);
    Ok(if expires.is_some() {
        out.rescheduling()
    } else {
        out
    })
}

fn list(st: &State, a: List, now: i64) -> Result<Value, Error> {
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
    let items = clip_item::list(&st.store.db, kind, pinned)?;
    if a.query.trim().is_empty() {
        return Ok(to_json(&items.into_iter().take(limit).collect::<Vec<_>>()));
    }
    let q = search::parse(&a.query, search::day_start(now));
    let mut hits: Vec<(f64, ClipItem)> = items
        .into_iter()
        .filter_map(|c| {
            let doc = search::Doc {
                title: &c.title,
                text: &c.text,
                source_app: &c.source_app,
                files: &c.files,
                copied_at_ms: c.copied_at_ms,
            };
            search::score(&q, &doc).map(|s| (s, c))
        })
        .collect();
    // Best match first; equal scores keep newest first (the list was already newest first).
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(to_json(
        &hits
            .into_iter()
            .take(limit)
            .map(|(_, c)| c)
            .collect::<Vec<_>>(),
    ))
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    Ok(match method {
        "clipboard.add" => add(st, parse(args)?, now)?,
        "clipboard.list" => Outcome::reply(list(st, parse(args)?, now)?),
        "clipboard.state" => Outcome::reply(state(st, now)?),
        "clipboard.use" => {
            let a: Id = parse(args)?;
            let v = to_json(&clip_item::touch(&st.store.db, &a.id, now, None, None)?);
            Outcome::with(v.clone(), vec![("clipboard.added", v)])
        }
        "clipboard.pin" => {
            let a: Pin = parse(args)?;
            if let Some(b) = &a.pinboard {
                if !pinboard::exists(&st.store.db, b)? {
                    return Err(Error::NotFound(format!("pinboard {b}")));
                }
            }
            let v = to_json(&clip_item::set_pinboard(
                &st.store.db,
                &a.id,
                a.pinboard.as_deref(),
            )?);
            Outcome::with(v.clone(), vec![("clipboard.changed", v)])
        }
        "clipboard.forget" => {
            let a: Id = parse(args)?;
            let gone = clip_item::delete_where(&st.store.db, "id = ?1", rusqlite::params![a.id])?;
            if gone.is_empty() {
                return Err(Error::NotFound(format!("clipboard item {}", a.id)));
            }
            Outcome::with(ok(), removed(st, gone))
        }
        "clipboard.clear" => {
            let a: Clear = parse(args)?;
            let since = match a.range.as_str() {
                "hour" => now - 3_600_000,
                "today" => search::day_start(now),
                "all" => i64::MIN,
                r => return Err(Error::BadArgs(format!("range {r}"))),
            };
            let gone = clip_item::delete_where(
                &st.store.db,
                "pinboard IS NULL AND copied_at_ms >= ?1",
                rusqlite::params![since],
            )?;
            let n = gone.len() as u32;
            removed(st, gone); // drop blobs; one cleared event instead of n removed
            Outcome::with(json!(n), vec![("clipboard.cleared", json!({ "count": n }))])
                .rescheduling()
        }
        "clipboard.pause" => {
            let a: Pause = parse(args)?;
            let until = a.until_ms.filter(|t| *t > now).map(|t| t.to_string());
            clip_item::kv_set(&st.store.db, PAUSE_KEY, until.as_deref())?;
            let v = state(st, now)?;
            Outcome::with(v.clone(), vec![("clipboard.state", v)])
        }
        "clipboard.transforms" => {
            let a: Id = parse(args)?;
            let item = clip_item::get(&st.store.db, &a.id)?;
            let kind = Kind::parse(&item.kind).unwrap_or(Kind::Text);
            let ids = transforms::for_kind(kind);
            let list: Vec<Value> = dp_clipboard::catalog()
                .transform
                .iter()
                .filter(|t| ids.contains(&t.id.as_str()))
                .map(|t| json!({ "id": t.id, "name": t.name }))
                .collect();
            Outcome::reply(Value::Array(list))
        }
        "clipboard.transform" => {
            let a: Apply = parse(args)?;
            let item = clip_item::get(&st.store.db, &a.id)?;
            let kind = Kind::parse(&item.kind).unwrap_or(Kind::Text);
            let out = transforms::apply(&a.transform, kind, &item.text).map_err(|e| match e {
                transforms::TransformError::Unknown(t) => Error::NotFound(format!("transform {t}")),
                transforms::TransformError::NotFor(k) => {
                    Error::InvalidState(format!("{} does not apply to {k}", a.transform))
                }
                transforms::TransformError::Failed(m) => Error::InvalidState(m),
            })?;
            Outcome::reply(json!(out))
        }
        "pinboard.list" => Outcome::reply(to_json(&pinboard::list(&st.store.db)?)),
        "pinboard.create" => {
            let a: NewBoard = parse(args)?;
            let name = a.name.trim();
            if name.is_empty() {
                return Err(Error::BadArgs("name is empty".into()));
            }
            let p = Pinboard {
                id: st.new_id("p", now),
                name: name.into(),
                colour: a.colour,
                symbol: a.symbol,
            };
            pinboard::create(&st.store.db, &p, now)?;
            let v = to_json(&p);
            Outcome::with(v.clone(), vec![("pinboard.changed", v)])
        }
        "pinboard.delete" => {
            let a: Id = parse(args)?;
            if a.id == pinboard::DEFAULT {
                return Err(Error::InvalidState("the default pinboard stays".into()));
            }
            pinboard::delete(&st.store.db, &a.id)?;
            let mut events = vec![];
            for id in clip_item::unpin_board(&st.store.db, &a.id)? {
                events.push((
                    "clipboard.changed",
                    to_json(&clip_item::get(&st.store.db, &id)?),
                ));
            }
            events.push(("pinboard.removed", json!({ "id": a.id })));
            Outcome::with(ok(), events)
        }
        other => return Err(Error::UnknownMethod(other.to_string())),
    })
}
