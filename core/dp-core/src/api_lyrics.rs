//! API: lyrics.now — lyrics of the current track. The platform fetches them (LRCLIB, or Spicy Lyrics with
//! the user's own key, api_lyrics_key.rs) on first ask; LRC is parsed here.

use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;

use crate::api::{to_json, Events, Outcome};
use crate::core::State;
use crate::error::Error;

/// What the platform needs to look a track up.
#[derive(Debug, Clone, PartialEq)]
pub struct LyricsQuery {
    pub track: String,
    pub artist: String,
    pub title: String,
    pub album: String,
    pub length_ms: u64,
    /// "" unless the player is Spotify.
    pub spotify_id: String,
    /// Ask Spicy Lyrics first (the user gave a key).
    pub spicy: bool,
}

/// Platform lyrics fetcher: starts a lookup and later calls `Core::set_lyrics`.
pub type LyricsFetch = Arc<dyn Fn(LyricsQuery) + Send + Sync>;

/// Matches `type.LyricWord`: a word or syllable; a line's words joined are its text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LyricWord {
    pub at_ms: u64,
    pub text: String,
}

/// Matches `type.LyricLine`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LyricLine {
    pub at_ms: u64,
    pub text: String,
    /// Empty when only the line's start is known.
    pub words: Vec<LyricWord>,
}

/// Matches `type.Lyrics`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lyrics {
    pub track: String,
    pub state: &'static str,
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub credit: String,
    pub credit_url: Option<String>,
}

impl Lyrics {
    pub fn empty(track: &str, state: &'static str) -> Self {
        Lyrics {
            track: track.into(),
            state,
            synced: false,
            lines: vec![],
            credit: String::new(),
            credit_url: None,
        }
    }
}

/// "artist — title" of the current track; None when nothing has a title.
pub fn track_key(media: Option<&Value>) -> Option<String> {
    let m = media?;
    let title = m["title"].as_str().filter(|t| !t.is_empty())?;
    let artist = m["artist"].as_str().unwrap_or_default();
    Some(format!("{artist} — {title}"))
}

/// "[01:02.34]text" lines -> sorted lines; several stamps on one line all count. Tags like [ar:..] are skipped.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut out = vec![];
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut stamps = vec![];
        while let Some(body) = rest.strip_prefix('[') {
            let Some((tag, after)) = body.split_once(']') else {
                break;
            };
            match stamp_ms(tag) {
                Some(ms) => stamps.push(ms),
                None => break,
            }
            rest = after;
        }
        for ms in stamps {
            out.push(LyricLine {
                at_ms: ms,
                text: rest.trim().to_string(),
                words: vec![],
            });
        }
    }
    out.sort_by_key(|l| l.at_ms);
    out
}

/// "mm:ss.xx" or "mm:ss" -> ms.
fn stamp_ms(tag: &str) -> Option<u64> {
    let (m, s) = tag.split_once(':')?;
    let m: u64 = m.trim().parse().ok()?;
    let (sec, frac) = s.split_once('.').unwrap_or((s, "0"));
    let sec: u64 = sec.parse().ok()?;
    let frac_ms = match frac.len() {
        1 => frac.parse::<u64>().ok()? * 100,
        2 => frac.parse::<u64>().ok()? * 10,
        3 => frac.parse::<u64>().ok()?,
        _ => return None,
    };
    Some(m * 60_000 + sec * 1000 + frac_ms)
}

/// Lyrics from the fetcher's answer: synced when there are stamps, else plain lines.
pub fn from_answer(track: &str, synced: Option<&str>, plain: Option<&str>) -> Lyrics {
    let lines = synced.map(parse_lrc).unwrap_or_default();
    if !lines.is_empty() {
        return Lyrics {
            track: track.into(),
            state: "found",
            synced: true,
            lines,
            ..Lyrics::empty(track, "found")
        };
    }
    let lines: Vec<LyricLine> = plain
        .unwrap_or_default()
        .lines()
        .map(|t| LyricLine {
            at_ms: 0,
            text: t.trim().into(),
            words: vec![],
        })
        .collect();
    if lines.iter().all(|l| l.text.is_empty()) {
        return Lyrics::empty(track, "none");
    }
    Lyrics {
        track: track.into(),
        state: "found",
        synced: false,
        lines,
        ..Lyrics::empty(track, "found")
    }
}

pub(crate) fn dispatch(st: &mut State, method: &str, args: Value) -> Result<Outcome, Error> {
    if method != "lyrics.now" {
        return crate::api_lyrics_key::dispatch(st, method, args);
    }
    Ok(Outcome::reply(to_json(&now(st))))
}

/// The source changed: whoever shows lyrics gets them from the new one.
pub(crate) fn ask_again(st: &mut State) -> Events {
    if st.lyrics.take().is_none() {
        return vec![]; // nobody asked yet
    }
    vec![("lyrics.changed", to_json(&now(st)))]
}

/// The current track's lyrics; the first ask for a track starts the lookup.
fn now(st: &mut State) -> Lyrics {
    let Some(track) = track_key(st.media.as_ref()) else {
        return Lyrics::empty("", "off");
    };
    if let Some(l) = st.lyrics.as_ref().filter(|l| l.track == track) {
        return l.clone();
    }
    let l = match st.lyrics_fetch.clone() {
        Some(fetch) => {
            let m = st.media.as_ref().expect("track_key checked media");
            let s = |k: &str| m[k].as_str().unwrap_or_default().to_string();
            fetch(LyricsQuery {
                track: track.clone(),
                artist: s("artist"),
                title: s("title"),
                album: s("album"),
                length_ms: m["length_ms"].as_u64().unwrap_or(0),
                spotify_id: s("spotify_id"),
                spicy: st.settings.island.spicy_lyrics,
            });
            Lyrics::empty(&track, "fetching")
        }
        None => Lyrics::empty(&track, "none"),
    };
    st.lyrics = Some(l.clone());
    l
}

impl crate::core::Core {
    /// Installs the platform lyrics fetcher (lyrics.now calls it once per track).
    pub fn set_lyrics_fetch(&self, f: LyricsFetch) {
        self.shared.state.lock().unwrap().lyrics_fetch = Some(f);
    }

    /// The fetcher's answer; emits lyrics.changed (dropped if the track changed meanwhile).
    pub fn set_lyrics(&self, l: Lyrics) {
        {
            let mut st = self.shared.state.lock().unwrap();
            if st.lyrics.as_ref().map(|l| l.track.as_str()) != Some(l.track.as_str()) {
                return;
            }
            st.lyrics = Some(l.clone());
        }
        let v = serde_json::to_value(&l).unwrap_or_default();
        self.shared.emit_all(vec![("lyrics.changed", v)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_parsing() {
        let lrc = "[ar:Someone]\n[00:12.30]Hello\n[00:05.1][01:00.000]Chorus\nno stamp\n[00:20]";
        let l = parse_lrc(lrc);
        let got: Vec<_> = l.iter().map(|l| (l.at_ms, l.text.as_str())).collect();
        assert_eq!(
            got,
            [
                (5100, "Chorus"),
                (12300, "Hello"),
                (20000, ""),
                (60000, "Chorus")
            ]
        );
    }

    #[test]
    fn answers() {
        let a = from_answer("t", Some("[00:01.00]x"), Some("x"));
        assert!(a.synced && a.state == "found");
        let b = from_answer("t", Some(""), Some("one\ntwo"));
        assert!(!b.synced && b.lines.len() == 2);
        assert_eq!(from_answer("t", None, Some("  ")).state, "none");
    }
}
