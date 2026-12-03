//! Lyrics: looks the current track up on LRCLIB (lrclib.net, the only network call DockPlus makes on its own).

use std::sync::Arc;
use std::time::Duration;

use dp_core::{Core, LyricsQuery};
use tokio::sync::mpsc::UnboundedReceiver;

const BASE: &str = "https://lrclib.net/api";
const AGENT: &str = concat!(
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

/// Answers each lyrics.now miss; one lookup at a time, the core drops answers for a track no longer playing.
pub async fn run(core: Arc<Core>, mut asks: UnboundedReceiver<LyricsQuery>) {
    while let Some(q) = asks.recv().await {
        let track = q.track.clone();
        let got = tokio::task::spawn_blocking(move || lookup(&q)).await;
        match got {
            Ok(Ok(Some((synced, plain)))) => {
                core.set_lyrics(&track, synced.as_deref(), plain.as_deref())
            }
            Ok(Ok(None)) => core.set_lyrics(&track, None, None),
            Ok(Err(e)) => {
                eprintln!("dockplusd: lyrics: {e}");
                core.set_lyrics(&track, None, None);
            }
            Err(e) => eprintln!("dockplusd: lyrics task: {e}"),
        }
    }
}
