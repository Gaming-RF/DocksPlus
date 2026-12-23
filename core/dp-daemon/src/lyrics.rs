//! Lyrics: looks the current track up on LRCLIB (lrclib.net, the only network call DockPlus makes on its own), after
//! Spicy Lyrics when the user gave a key (spicy_fetch.rs).

use std::sync::Arc;
use std::time::{Duration, Instant};

use dp_core::{lrc_lyrics, Core, KeyChange, Lyrics, LyricsQuery};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::keyring;
use crate::spicy_fetch::{self, Spicy};

const BASE: &str = "https://lrclib.net/api";
pub const AGENT: &str = concat!(
    "DockPlus/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/Gaming-RF/DocksPlus)"
);

/// (synced LRC, plain text).
type Found = (Option<String>, Option<String>);

/// The lyrics of a track; None when LRCLIB has nothing.
fn lookup(q: &LyricsQuery) -> Result<Option<Found>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .user_agent(AGENT)
        .build();
    let mut req = agent
        .get(&format!("{BASE}/get"))
        .query("artist_name", &q.artist)
        .query("track_name", &q.title);
    if !q.album.is_empty() {
        req = req.query("album_name", &q.album);
    }
    if q.length_ms > 0 {
        req = req.query("duration", &(q.length_ms / 1000).to_string());
    }
    let one = match req.call() {
        Ok(r) => Some(
            r.into_json::<serde_json::Value>()
                .map_err(|e| e.to_string())?,
        ),
        Err(ureq::Error::Status(404, _)) => None,
        Err(e) => return Err(e.to_string()),
    };
    // No exact match (album or length differ): the best search hit.
    let hit = match one {
        Some(v) => v,
        None => {
            let r = agent
                .get(&format!("{BASE}/search"))
                .query("artist_name", &q.artist)
                .query("track_name", &q.title)
                .call()
                .map_err(|e| e.to_string())?;
            let list: Vec<serde_json::Value> = r.into_json().map_err(|e| e.to_string())?;
            match list.into_iter().next() {
                Some(v) => v,
                None => return Ok(None),
            }
        }
    };
    let s = |k: &str| hit[k].as_str().map(str::to_string);
    Ok(Some((s("syncedLyrics"), s("plainLyrics"))))
}

fn lrclib(q: &LyricsQuery) -> Lyrics {
    let (synced, plain) = match lookup(q) {
        Ok(found) => found.unwrap_or_default(),
        Err(e) => {
            eprintln!("dockplusd: lyrics: {e}");
            (None, None)
        }
    };
    lrc_lyrics(&q.track, synced.as_deref(), plain.as_deref())
}

/// What the core asks for, in order: a key change always lands before the lookups that follow it.
pub enum Ask {
    Track(LyricsQuery),
    Key(KeyChange),
}

/// The optional source: its key once read, and until when it is left alone.
#[derive(Default)]
struct SpicySource {
    key: Option<String>,
    pause: Option<Instant>,
}

/// A refused key is tried again this much later (it may have been approved meanwhile).
const REFUSED_PAUSE: Duration = Duration::from_secs(3600);

/// How long an unlock prompt may stay open; lookups wait meanwhile.
const PROMPT_WAIT: Duration = Duration::from_secs(120);

impl SpicySource {
    /// The key, unless there is none to use right now (the core hears why).
    async fn key(&mut self, core: &Core) -> Option<String> {
        if self.pause.is_some_and(|t| Instant::now() < t) {
            return None;
        }
        if self.key.is_none() {
            match keyring::load().await {
                Ok(Some(k)) => self.key = Some(k),
                Ok(None) => core.set_lyrics_problem(Some("missing")),
                Err(why) => core.set_lyrics_problem(Some(why)),
            }
        }
        self.key.clone()
    }

    async fn find(&mut self, core: &Core, q: &LyricsQuery) -> Option<Lyrics> {
        let key = self.key(core).await?;
        let q = q.clone();
        let got =
            tokio::task::spawn_blocking(move || spicy_fetch::lookup(spicy_fetch::BASE, &key, &q));
        match got.await.unwrap_or_else(|e| Spicy::Failed(e.to_string())) {
            Spicy::Found(l) => {
                core.set_lyrics_problem(None);
                return Some(l);
            }
            Spicy::Nothing => core.set_lyrics_problem(None),
            Spicy::Refused => {
                eprintln!("dockplusd: Spicy Lyrics refused the key");
                self.pause = Some(Instant::now() + REFUSED_PAUSE);
                core.set_lyrics_problem(Some("refused"));
            }
            Spicy::Busy(wait) => {
                eprintln!(
                    "dockplusd: Spicy Lyrics is busy, back in {} s",
                    wait.as_secs()
                );
                self.pause = Some(Instant::now() + wait);
            }
            Spicy::Failed(e) => eprintln!("dockplusd: Spicy Lyrics: {e}"),
        }
        None
    }

    async fn change(&mut self, core: &Core, change: KeyChange) {
        *self = SpicySource::default();
        match change {
            KeyChange::Save(key) => {
                let kept = tokio::time::timeout(PROMPT_WAIT, keyring::save(&key))
                    .await
                    .unwrap_or(Err(keyring::LOCKED));
                if kept.is_ok() {
                    self.key = Some(key);
                }
                core.lyrics_key_saved(kept);
            }
            KeyChange::Forget => {
                if let Err(why) = keyring::forget().await {
                    core.set_lyrics_problem(Some(why));
                }
            }
        }
    }
}

/// Answers each lyrics.now miss; one lookup at a time, the core drops answers for a track no longer playing.
pub async fn run(core: Arc<Core>, mut asks: UnboundedReceiver<Ask>) {
    let mut spicy = SpicySource::default();
    while let Some(ask) = asks.recv().await {
        let q = match ask {
            Ask::Key(change) => {
                spicy.change(&core, change).await;
                continue;
            }
            Ask::Track(q) => q,
        };
        let first = if q.spicy {
            spicy.find(&core, &q).await
        } else {
            None
        };
        if let Some(l) = first.as_ref().filter(|l| l.synced) {
            core.set_lyrics(l.clone());
            continue;
        }
        // Nothing there, or words without timing: LRCLIB may have them in time with the song.
        match tokio::task::spawn_blocking(move || lrclib(&q)).await {
            Ok(l) => core.set_lyrics(first.filter(|_| !l.synced).unwrap_or(l)),
            Err(e) => eprintln!("dockplusd: lyrics task: {e}"),
        }
    }
}
