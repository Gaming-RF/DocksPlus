//! API: awake.* (keep awake; the daemon holds the inhibitor), colour.* (picked-colour recents), tools.run, counter.*.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;
use crate::objects::clip_item::{kv_get, kv_set};

const COLOURS_KEY: &str = "colour.recent";
const MAX_COLOURS: usize = 12;

/// Matches `type.AwakeState`. In memory only: keeping awake never survives a restart.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AwakeState {
    pub on: bool,
    pub since_ms: Option<i64>,
}

#[derive(Deserialize)]
struct On {
    on: bool,
}
#[derive(Deserialize)]
struct CounterArgs {
    by: Option<i64>,
    count: Option<i64>,
}

const COUNTER_KEY: &str = "counter.count";

fn counter(st: &State) -> Result<i64, Error> {
    Ok(kv_get(&st.store.db, COUNTER_KEY)?
        .and_then(|s| s.parse().ok())
        .unwrap_or(0))
}

#[derive(Deserialize)]
struct Run {
    tool: String,
    input: String,
    utc_offset_min: i64,
}

/// Random bytes for the generator; a clock-based fallback only where the OS has no /dev/urandom.
fn random(now: i64) -> Vec<u8> {
    use std::io::Read;
    let mut b = vec![0u8; 64];
    match std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)) {
        Ok(()) => b,
        Err(_) => now.to_le_bytes().repeat(8),
    }
}

#[derive(Deserialize)]
struct Hex {
    hex: String,
}

/// "#AbC" / "abcdef" / "#aabbcc" -> "#aabbcc"; anything else is refused.
pub fn normalise_hex(s: &str) -> Option<String> {
    let h = s.trim().trim_start_matches('#');
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let full = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 => h.to_string(),
        _ => return None,
    };
    Some(format!("#{}", full.to_ascii_lowercase()))
}

fn colours(st: &State) -> Result<Vec<String>, Error> {
    Ok(kv_get(&st.store.db, COLOURS_KEY)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    match method {
        "awake.state" => Ok(Outcome::reply(to_json(&st.awake))),
        "awake.set" => {
            let a: On = parse(args)?;
            if a.on != st.awake.on {
                st.awake = AwakeState {
                    on: a.on,
                    since_ms: a.on.then_some(now),
                };
            }
            let v = to_json(&st.awake);
            Ok(Outcome::with(v.clone(), vec![("awake.state", v)]))
        }
        "tools.run" => {
            let a: Run = parse(args)?;
            if a.tool == "dictionary" {
                // The system word list (offline); a system without one gets a hint from spell().
                let words = ["/usr/share/dict/words", "/usr/dict/words"]
                    .iter()
                    .find_map(|p| std::fs::read_to_string(p).ok())
                    .unwrap_or_default();
                let out = match dp_widgets::quick_words::spell(&a.input, &words) {
                    Ok(lines) => json!({ "lines": lines, "qr": [], "error": "" }),
                    Err(e) => json!({ "lines": [], "qr": [], "error": e }),
                };
                return Ok(Outcome::reply(out));
            }
            if !dp_widgets::quick::TOOLS.contains(&a.tool.as_str()) {
                return Err(Error::BadArgs(format!("unknown tool {}", a.tool)));
            }
            let out =
                dp_widgets::quick::run(&a.tool, &a.input, now, a.utc_offset_min, &random(now));
            Ok(Outcome::reply(to_json(&out)))
        }
        "counter.get" => Ok(Outcome::reply(json!({ "count": counter(st)? }))),
        "counter.add" | "counter.set" => {
            let a: CounterArgs = parse(args)?;
            let n = if method == "counter.add" {
                counter(st)?.saturating_add(a.by.unwrap_or(1))
            } else {
                a.count.unwrap_or(0)
            };
            kv_set(&st.store.db, COUNTER_KEY, Some(&n.to_string()))?;
            let v = json!({ "count": n });
            Ok(Outcome::with(v.clone(), vec![("counter.changed", v)]))
        }
        "colour.recent" => Ok(Outcome::reply(to_json(&colours(st)?))),
        "colour.add" => {
            let a: Hex = parse(args)?;
            let hex = normalise_hex(&a.hex)
                .ok_or_else(|| Error::BadArgs(format!("not a colour: {}", a.hex)))?;
            let mut list = colours(st)?;
            list.retain(|c| *c != hex);
            list.insert(0, hex);
            list.truncate(MAX_COLOURS);
            kv_set(
                &st.store.db,
                COLOURS_KEY,
                Some(&serde_json::to_string(&list)?),
            )?;
            let v = to_json(&list);
            Ok(Outcome::with(
                v.clone(),
                vec![("colour.recent", json!({ "colours": v }))],
            ))
        }
        _ => Err(Error::UnknownMethod(method.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::dispatch as call;

    #[test]
    fn hex_forms() {
        assert_eq!(normalise_hex("#AbC").as_deref(), Some("#aabbcc"));
        assert_eq!(normalise_hex(" 12ab9F ").as_deref(), Some("#12ab9f"));
        assert_eq!(normalise_hex("#12345"), None);
        assert_eq!(normalise_hex("red"), None);
    }

    #[test]
    fn awake_toggles_and_colours_dedupe() {
        let mut st = State::for_test();
        let out = call(&mut st, "awake.set", json!({ "on": true }), 50).unwrap();
        assert_eq!(out.reply, json!({ "on": true, "since_ms": 50 }));
        let out = call(&mut st, "awake.set", json!({ "on": true }), 90).unwrap();
        assert_eq!(
            out.reply["since_ms"], 50,
            "switching on again keeps the start"
        );
        call(&mut st, "awake.set", json!({ "on": false }), 99).unwrap();
        assert_eq!(st.awake, AwakeState::default());

        for c in ["#111111", "#222222", "#111"] {
            call(&mut st, "colour.add", json!({ "hex": c }), 1).unwrap();
        }
        let out = call(&mut st, "colour.add", json!({ "hex": "#111111" }), 1).unwrap();
        assert_eq!(out.reply, json!(["#111111", "#222222"]));
        assert!(call(&mut st, "colour.add", json!({ "hex": "nope" }), 1).is_err());

        let out = call(
            &mut st,
            "tools.run",
            json!({ "tool": "calculator", "input": "6*7", "utc_offset_min": 0 }),
            1,
        )
        .unwrap();
        assert_eq!(out.reply["lines"][0]["value"], "42");
        assert!(call(
            &mut st,
            "tools.run",
            json!({ "tool": "rm", "input": "", "utc_offset_min": 0 }),
            1
        )
        .is_err());

        call(&mut st, "counter.add", json!({}), 1).unwrap();
        let out = call(&mut st, "counter.add", json!({ "by": -3 }), 1).unwrap();
        assert_eq!(out.reply, json!({ "count": -2 }));
        call(&mut st, "counter.set", json!({ "count": 0 }), 1).unwrap();
        let out = call(&mut st, "counter.get", json!({}), 1).unwrap();
        assert_eq!(out.reply, json!({ "count": 0 }));
    }
}
