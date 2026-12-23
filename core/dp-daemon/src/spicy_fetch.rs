//! Spicy Lyrics lookups with the user's own secret key: the track's Spotify id, else an exact search match, then its lyrics.

use std::time::Duration;

use dp_core::{is_spicy_id, spicy_lyrics, spicy_match, Lyrics, LyricsQuery};
use serde_json::Value;

pub const BASE: &str = "https://api.spicylyrics.org";

#[derive(Debug, PartialEq)]
pub enum Spicy {
    Found(Lyrics),
    /// Not in their catalogue.
    Nothing,
    /// The key is wrong, revoked or not approved.
    Refused,
    /// Rate limited or down: leave them alone this long.
    Busy(Duration),
    Failed(String),
}

/// The JSON reply, or how it went wrong.
fn get(agent: &ureq::Agent, url: &str, key: &str, query: &[(&str, &str)]) -> Result<Value, Spicy> {
    let mut req = agent
        .get(url)
        .set("Authorization", &format!("Bearer {key}"));
    for (k, v) in query {
        req = req.query(k, v);
    }
    match req.call() {
        Ok(r) if r.status() == 200 => r
            .into_string()
            .map_err(|e| Spicy::Failed(e.to_string()))
            .and_then(|s| serde_json::from_str(&s).map_err(|e| Spicy::Failed(e.to_string()))),
        // Redirects are not followed: the key goes to this host only.
        Ok(r) => Err(Spicy::Failed(format!("answered {}", r.status()))),
        Err(ureq::Error::Status(404, _)) => Err(Spicy::Nothing),
        Err(ureq::Error::Status(401 | 403, _)) => Err(Spicy::Refused),
        Err(ureq::Error::Status(429 | 503, r)) => {
            let s = r.header("retry-after").and_then(|v| v.trim().parse().ok());
            let s: u64 = s.unwrap_or(60);
            Err(Spicy::Busy(Duration::from_secs(s.clamp(1, 3600))))
        }
        Err(ureq::Error::Status(code, _)) => Err(Spicy::Failed(format!("answered {code}"))),
        Err(ureq::Error::Transport(t)) => Err(Spicy::Failed(t.kind().to_string())),
    }
}

fn search(agent: &ureq::Agent, base: &str, key: &str, q: &LyricsQuery) -> Result<String, Spicy> {
    let seconds = (q.length_ms / 1000).to_string();
    let mut query = vec![("title", q.title.as_str()), ("limit", "1")];
    for (k, v) in [("artist", &q.artist), ("album", &q.album)] {
        if !v.is_empty() {
            query.push((k, v));
        }
    }
    if q.length_ms > 0 {
        query.push(("duration", &seconds));
    }
    let r = get(agent, &format!("{base}/v1/tracks/search"), key, &query)?;
    spicy_match(&r).ok_or(Spicy::Nothing)
}

pub fn lookup(base: &str, key: &str, q: &LyricsQuery) -> Spicy {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .redirects(0)
        .user_agent(crate::lyrics::AGENT)
        .build();
    let go = || {
        let id = if is_spicy_id(&q.spotify_id) {
            q.spotify_id.clone()
        } else {
            search(&agent, base, key, q)?
        };
        let r = get(&agent, &format!("{base}/v1/lyrics/{id}"), key, &[])?;
        let l = spicy_lyrics(&q.track, &r);
        if l.lines.is_empty() {
            return Err(Spicy::Nothing);
        }
        Ok(Spicy::Found(l))
    };
    go().unwrap_or_else(|e| e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};

    /// Answers each request in turn with (status line and headers, body); hands back what was asked.
    fn server(
        answers: Vec<(&'static str, &'static str)>,
    ) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let mut asked = vec![];
            for (head, body) in answers {
                let (mut s, _) = l.accept().unwrap();
                let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
                let mut req = String::new();
                while let Some(Ok(l)) = lines
                    .next()
                    .filter(|l| l.as_ref().is_ok_and(|l| !l.is_empty()))
                {
                    req += &format!("{l}\n");
                }
                asked.push(req);
                let n = body.len();
                write!(
                    s,
                    "HTTP/1.1 {head}\r\nConnection: close\r\nContent-Length: {n}\r\n\r\n{body}"
                )
                .unwrap();
            }
            asked
        });
        (base, t)
    }

    fn query(spotify_id: &str) -> LyricsQuery {
        LyricsQuery {
            track: "A — T & U".into(),
            artist: "A".into(),
            title: "T & U".into(),
            album: String::new(),
            length_ms: 61_500,
            spotify_id: spotify_id.into(),
            spicy: true,
        }
    }

    const LYRICS: &str = r#"{"Body":{"Type":"Line","source":"apple_music","Content":[{"Type":"Vocal","Text":"Hi","StartTime":2}]}}"#;

    #[test]
    fn asks_by_spotify_id_or_searches_first() {
        let (base, t) = server(vec![("200 OK", LYRICS)]);
        let Spicy::Found(l) = lookup(&base, "sl_sk_k", &query("abc")) else {
            panic!()
        };
        assert_eq!((l.lines[0].at_ms, l.synced), (2000, true));
        let asked = t.join().unwrap();
        assert!(asked[0].starts_with("GET /v1/lyrics/abc HTTP"));
        assert!(asked[0].contains("Authorization: Bearer sl_sk_k"));

        let hit = r#"{"Body":{"results":[{"id":"xyz","tier":"exact"}]}}"#;
        let (base, t) = server(vec![("200 OK", hit), ("200 OK", LYRICS)]);
        assert!(matches!(lookup(&base, "k", &query("")), Spicy::Found(_)));
        let asked = t.join().unwrap();
        let first = asked[0].lines().next().unwrap();
        assert!(
            first.contains("/v1/tracks/search?title=T+%26+U&")
                || first.contains("title=T%20%26%20U&"),
            "{first}"
        );
        assert!(
            first.contains("artist=A") && first.contains("duration=61") && !first.contains("album")
        );
        assert!(asked[1].starts_with("GET /v1/lyrics/xyz "));

        let other = r#"{"Body":{"results":[{"id":"xyz","tier":"version"}]}}"#;
        let (base, _t) = server(vec![("200 OK", other)]);
        assert_eq!(lookup(&base, "k", &query("")), Spicy::Nothing);
    }

    #[test]
    fn errors_say_what_to_do_next() {
        for (head, want) in [
            ("401 Unauthorized", Spicy::Refused),
            ("403 Forbidden", Spicy::Refused),
            ("404 Not Found", Spicy::Nothing),
            (
                "429 Too Many Requests\r\nRetry-After: 7",
                Spicy::Busy(Duration::from_secs(7)),
            ),
            ("503 Unavailable", Spicy::Busy(Duration::from_secs(60))),
            ("500 Oops", Spicy::Failed("answered 500".into())),
            (
                "302 Found\r\nLocation: http://127.0.0.1:1/x",
                Spicy::Failed("answered 302".into()),
            ),
        ] {
            let (base, _t) = server(vec![(head, "{}")]);
            assert_eq!(lookup(&base, "k", &query("abc")), want, "{head}");
        }
    }
}
