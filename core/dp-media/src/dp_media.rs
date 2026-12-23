//! dp-media: picks the current player and shapes `type.NowPlaying` (pure); mpris.rs feeds it from D-Bus on Linux.

pub mod mpris;

use serde::Serialize;

/// One player's state as read from the platform (MPRIS on Linux).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Raw {
    /// Bus name, e.g. org.mpris.MediaPlayer2.spotify
    pub name: String,
    pub identity: String,
    /// Playing | Paused | Stopped
    pub status: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album: String,
    pub art_url: String,
    pub length_us: i64,
    pub position_us: i64,
    pub track_id: String,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
}

/// Matches `type.NowPlaying` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NowPlaying {
    pub player: String,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_path: Option<String>,
    /// https art (fetched only with island.remote_art on); "" for local or no art.
    pub art_url: String,
    pub length_ms: u64,
    pub position_ms: u64,
    pub position_at_ms: i64,
    pub playing: bool,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// "" from other players.
    pub spotify_id: String,
}

/// Spotify's track id from its MPRIS track id; "" for ads, episodes and other players.
fn spotify_id(track_id: &str) -> String {
    ["/com/spotify/track/", "spotify:track:"]
        .iter()
        .find_map(|p| track_id.strip_prefix(p))
        .filter(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or_default()
        .to_string()
}

/// file:// URL -> local path. https art is fetched only when the user opts in (island.remote_art).
pub fn art_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (
            bytes[i],
            bytes.get(i + 1).and_then(|b| hex(*b)),
            bytes.get(i + 2).and_then(|b| hex(*b)),
        ) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (b, _, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok().filter(|p| p.starts_with('/'))
}

/// Short app name when the player gives no Identity: org.mpris.MediaPlayer2.firefox.instance_1_2 -> firefox
fn app_from_name(name: &str) -> String {
    let rest = name.strip_prefix("org.mpris.MediaPlayer2.").unwrap_or(name);
    rest.split('.').next().unwrap_or(rest).to_string()
}

pub fn now_playing(r: &Raw, now_ms: i64) -> NowPlaying {
    NowPlaying {
        player: r.name.clone(),
        app: if r.identity.is_empty() {
            app_from_name(&r.name)
        } else {
            r.identity.clone()
        },
        title: r.title.clone(),
        artist: r.artists.join(", "),
        album: r.album.clone(),
        art_path: art_path(&r.art_url),
        art_url: if r.art_url.starts_with("https://") {
            r.art_url.clone()
        } else {
            String::new()
        },
        length_ms: (r.length_us.max(0) / 1000) as u64,
        position_ms: (r.position_us.max(0) / 1000) as u64,
        position_at_ms: now_ms,
        playing: r.status == "Playing",
        can_next: r.can_next,
        can_prev: r.can_prev,
        can_seek: r.can_seek && r.length_us > 0,
        spotify_id: spotify_id(&r.track_id),
    }
}

/// Proxies that mirror another player (would show every track twice).
const MIRRORS: &[&str] = &["org.mpris.MediaPlayer2.playerctld"];

/// The player to show: a playing one first (most recently started), else the most recently active paused one.
/// `last_active` = when each player was last seen playing (ms; 0 = never). Players without a title are skipped.
pub fn pick(players: &[Raw], last_active: impl Fn(&str) -> i64) -> Option<&Raw> {
    players
        .iter()
        .filter(|p| !p.title.is_empty() && p.status != "Stopped")
        .filter(|p| !MIRRORS.contains(&p.name.as_str()))
        .max_by_key(|p| {
            (
                p.status == "Playing",
                last_active(&p.name),
                std::cmp::Reverse(p.name.clone()),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(name: &str, status: &str, title: &str) -> Raw {
        Raw {
            name: name.into(),
            status: status.into(),
            title: title.into(),
            ..Raw::default()
        }
    }

    #[test]
    fn playing_beats_paused_and_recent_beats_old() {
        let ps = [
            raw("a", "Paused", "A"),
            raw("b", "Playing", "B"),
            raw("c", "Playing", "C"),
        ];
        let active = |n: &str| match n {
            "b" => 10,
            "c" => 20,
            "a" => 30,
            _ => 0,
        };
        assert_eq!(pick(&ps, active).unwrap().name, "c");
        let paused = [
            raw("a", "Paused", "A"),
            raw("d", "Paused", "D"),
            raw("e", "Stopped", "E"),
            raw("f", "Playing", ""),
        ];
        assert_eq!(
            pick(&paused, |n| if n == "d" { 5 } else { 0 })
                .unwrap()
                .name,
            "d"
        );
        assert!(pick(&[raw("x", "Stopped", "X")], |_| 0).is_none());
        let mirror = raw("org.mpris.MediaPlayer2.playerctld", "Playing", "B");
        assert_eq!(
            pick(&[mirror, raw("b", "Paused", "B")], |_| 0)
                .unwrap()
                .name,
            "b"
        );
    }

    #[test]
    fn shapes_now_playing() {
        let r = Raw {
            name: "org.mpris.MediaPlayer2.firefox.instance_1_23".into(),
            status: "Playing".into(),
            title: "T".into(),
            artists: vec!["A".into(), "B".into()],
            art_url: "file:///home/me/My%20Art.png".into(),
            length_us: 180_000_000,
            position_us: 1_500_000,
            can_seek: true,
            ..Raw::default()
        };
        let n = now_playing(&r, 42);
        assert_eq!((n.app.as_str(), n.artist.as_str()), ("firefox", "A, B"));
        assert_eq!(n.art_path.as_deref(), Some("/home/me/My Art.png"));
        assert_eq!(
            (n.length_ms, n.position_ms, n.position_at_ms),
            (180_000, 1500, 42)
        );
        assert!(n.playing && n.can_seek);
        assert_eq!(art_path("https://i.scdn.co/image/x"), None);
    }

    #[test]
    fn spotify_ids() {
        let id = "4PTG3Z6ehGkBFwjybzWkR8";
        assert_eq!(spotify_id(&format!("/com/spotify/track/{id}")), id);
        assert_eq!(spotify_id(&format!("spotify:track:{id}")), id);
        assert_eq!(spotify_id("/com/spotify/ad/000000012c6a9b0c"), "");
        assert_eq!(spotify_id("/org/mpris/MediaPlayer2/firefox"), "");
    }

    #[test]
    fn now_playing_matches_api_type() {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../api/dockplus.api.toml");
        let src = std::fs::read_to_string(p).unwrap();
        let start = src.find("[type.NowPlaying]").unwrap();
        let block = &src[start..][..src[start..].find("\n\n").unwrap()];
        let api: Vec<&str> = block
            .lines()
            .skip(1)
            .filter_map(|l| l.split_whitespace().next())
            .collect();
        let v = serde_json::to_value(now_playing(&Raw::default(), 0)).unwrap();
        let mut ours: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        let mut api = api;
        ours.sort();
        api.sort();
        assert_eq!(ours, api);
    }
}
