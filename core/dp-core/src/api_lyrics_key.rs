//! API: lyrics.source / lyrics.set_key — the user's own Spicy Lyrics key (optional source). The platform keeps the key in
//! the system keyring; the core passes it on once and only remembers that there is one (`island.spicy_lyrics`).

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{parse, Events, Outcome};
use crate::core::{Core, State};
use crate::error::Error;

/// What the platform should do with the key. No Debug: a key must not end up in a log.
pub enum KeyChange {
    /// Keep it, then call `Core::lyrics_key_saved`.
    Save(String),
    Forget,
}

pub type KeyKeeper = Arc<dyn Fn(KeyChange) + Send + Sync>;

#[derive(Default)]
pub struct KeyState {
    keeper: Option<KeyKeeper>,
    saving: bool,
    /// Matches `type.LyricsSource` problem.
    problem: Option<String>,
}

#[derive(Deserialize)]
struct Key {
    key: String,
}

fn source(st: &State) -> Value {
    json!({
        "spicy_lyrics": st.settings.island.spicy_lyrics,
        "saving": st.lyrics_key.saving,
        "problem": st.lyrics_key.problem,
    })
}

fn changed(st: &State) -> Events {
    vec![("lyrics.source", source(st))]
}

/// Errors never repeat what was typed.
fn check(key: &str) -> Result<(), Error> {
    let bad = |m: &str| Err(Error::BadArgs(m.into()));
    if key.starts_with("sl_pk_") {
        return bad("that is a client key (sl_pk_) for websites; DockPlus needs a Server app's secret key (sl_sk_)");
    }
    let plain = key.bytes().all(|b| b.is_ascii_graphic());
    if !key.starts_with("sl_sk_") || key.len() < 12 || key.len() > 256 || !plain {
        return bad("a Spicy Lyrics secret key starts with sl_sk_");
    }
    Ok(())
}

pub(crate) fn dispatch(st: &mut State, method: &str, args: Value) -> Result<Outcome, Error> {
    match method {
        "lyrics.source" => Ok(Outcome::reply(source(st))),
        "lyrics.set_key" => {
            let a: Key = parse(args)?;
            let key = a.key.trim();
            let Some(keep) = st.lyrics_key.keeper.clone() else {
                return Err(Error::InvalidState(
                    "a lyrics key cannot be kept on this system yet".into(),
                ));
            };
            let mut events = vec![];
            if key.is_empty() {
                st.settings.island.spicy_lyrics = false;
                st.save_settings()?;
                st.lyrics_key.saving = false;
                st.lyrics_key.problem = None;
                keep(KeyChange::Forget);
                events.extend(crate::api_lyrics::ask_again(st));
            } else {
                check(key)?;
                st.lyrics_key.saving = true;
                st.lyrics_key.problem = None;
                keep(KeyChange::Save(key.to_string()));
            }
            events.extend(changed(st));
            Ok(Outcome::with(source(st), events))
        }
        other => Err(Error::UnknownMethod(other.into())),
    }
}

impl Core {
    /// Installs the platform's key store (see `KeyChange`).
    pub fn set_lyrics_key_keeper(&self, f: KeyKeeper) {
        self.shared.state.lock().unwrap().lyrics_key.keeper = Some(f);
    }

    /// The answer to `KeyChange::Save`: kept, or a `type.LyricsSource` problem.
    pub fn lyrics_key_saved(&self, kept: Result<(), &str>) {
        let events = {
            let mut st = self.shared.state.lock().unwrap();
            if !st.lyrics_key.saving {
                return; // removed again meanwhile
            }
            st.lyrics_key.saving = false;
            st.lyrics_key.problem = kept.err().map(str::to_string);
            let mut events = vec![];
            if kept.is_ok() {
                st.settings.island.spicy_lyrics = true;
                if let Err(e) = st.save_settings() {
                    eprintln!("dockplus: save settings: {e}");
                }
                events.extend(crate::api_lyrics::ask_again(&mut st));
            }
            events.extend(changed(&st));
            events
        };
        self.shared.emit_all(events);
    }

    /// What is wrong with the source right now (None = it answered). Sent only when it changes.
    pub fn set_lyrics_problem(&self, problem: Option<&str>) {
        let events = {
            let mut st = self.shared.state.lock().unwrap();
            if st.lyrics_key.problem.as_deref() == problem {
                return;
            }
            st.lyrics_key.problem = problem.map(str::to_string);
            changed(&st)
        };
        self.shared.emit_all(events);
    }
}
