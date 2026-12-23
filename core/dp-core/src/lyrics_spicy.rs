//! Spicy Lyrics answers (api.spicylyrics.org /v1, optional source): picks the search match, turns a reply into `Lyrics`.

use serde_json::Value;

use crate::api_lyrics::{LyricLine, Lyrics};

/// Replies carry their data in `Body`.
fn body(reply: &Value) -> &Value {
    reply.get("Body").unwrap_or(reply)
}

/// The id to ask lyrics for: the best hit, only when it is the same recording (another version has other timings).
pub fn spicy_match(reply: &Value) -> Option<String> {
    let best = body(reply)["results"].get(0)?;
    let id = best["id"].as_str()?;
    (best["tier"] == "exact" && is_spicy_id(id)).then(|| id.to_string())
}

/// Ids go into the request path: Spotify, ISRC and Apple Music ids are all plain letters and digits.
pub fn is_spicy_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn ms(v: &Value) -> Option<u64> {
    let s = v.as_f64().filter(|s| s.is_finite() && *s >= 0.0)?;
    Some((s * 1000.0).round() as u64)
}

/// A vocal group's words: syllables joined, with a space wherever a word ends.
fn words(group: &Value) -> String {
    let mut out = String::new();
    for s in group["Syllables"].as_array().into_iter().flatten() {
        out.push_str(s["Text"].as_str().unwrap_or_default());
        if s["IsPartOfWord"] != true {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

/// One `Content` entry: start (when it has one) and text. Background vocals follow in brackets.
fn line(v: &Value) -> (Option<u64>, String) {
    let Some(lead) = v.get("Lead") else {
        let text = v["Text"].as_str().unwrap_or_default();
        return (ms(&v["StartTime"]), text.trim().to_string());
    };
    let start = ms(&lead["StartTime"]).or_else(|| ms(&lead["Syllables"][0]["StartTime"]));
    let mut text = words(lead);
    for b in v["Background"].as_array().into_iter().flatten() {
        let w = words(b);
        if !w.is_empty() {
            text = format!("{text} ({w})").trim().to_string();
        }
    }
    (start, text)
}

/// Who to name wherever these lyrics show, and the uploader's page.
fn credit(b: &Value) -> (String, Option<String>) {
    let who = |k: &str| b["UploadAttribution"][k]["username"].as_str();
    let up = &b["UploadAttribution"]["Uploader"];
    let name = match b["source"].as_str() {
        Some("apple_music") => "Apple Music via Spicy Lyrics",
        _ => "Spicy Lyrics",
    };
    let text = match (who("Uploader"), who("Maker")) {
        (Some(u), Some(m)) if u != m => format!("{name} · synced by {m}, uploaded by {u}"),
        (Some(u), _) => format!("{name} · uploaded by {u}"),
        _ => name.to_string(),
    };
    let url = up["url"].as_str().filter(|u| u.starts_with("https://"));
    (text, url.map(str::to_string))
}

/// `/v1/lyrics/{id}` -> lines. Word timings are read but only the line starts are kept for now.
pub fn spicy_lyrics(track: &str, reply: &Value) -> Lyrics {
    let b = body(reply);
    let list = b.get("Content").unwrap_or(&b["Lines"]);
    let parsed: Vec<_> = list.as_array().into_iter().flatten().map(line).collect();
    let synced = b["Type"] != "Static" && parsed.iter().any(|(start, _)| start.is_some());
    let mut last = 0;
    let mut lines: Vec<LyricLine> = parsed
        .into_iter()
        .filter(|(_, text)| !text.is_empty() || !synced)
        .map(|(start, text)| {
            last = start.unwrap_or(last); // a line without a start stays with the one before
            LyricLine {
                at_ms: if synced { last } else { 0 },
                text,
            }
        })
        .collect();
    if lines.iter().all(|l| l.text.is_empty()) {
        return Lyrics::empty(track, "none");
    }
    lines.sort_by_key(|l| l.at_ms);
    let (credit, credit_url) = credit(b);
    Lyrics {
        track: track.into(),
        state: "found",
        synced,
        lines,
        credit,
        credit_url,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn got(l: &Lyrics) -> Vec<(u64, &str)> {
        l.lines.iter().map(|l| (l.at_ms, l.text.as_str())).collect()
    }

    #[test]
    fn syllables_become_lines_with_credit() {
        let r = json!({"Body": {
        "Type": "Syllable", "source": "spicy_lyrics",
        "UploadAttribution": {
            "Uploader": {"id": "1", "username": "ada", "url": "https://spicylyrics.org/u/ada"},
            "Maker": {"id": "2", "username": "bo", "url": "https://spicylyrics.org/u/bo"}},
        "Content": [
            {"Type": "Vocal", "Lead": {"StartTime": 1.2345, "Syllables": [
                {"Text": "Hel", "StartTime": 1.2345, "IsPartOfWord": true},
                {"Text": "lo"}, {"Text": "there"}]},
             "Background": [{"Syllables": [{"Text": "oh"}, {"Text": "yes"}]}]},
            {"Type": "Vocal", "Lead": {"Syllables": [{"Text": "Bye", "StartTime": 4}]}}
        ]}});
        let l = spicy_lyrics("t", &r);
        assert!(l.synced);
        assert_eq!(got(&l), [(1235, "Hello there (oh yes)"), (4000, "Bye")]);
        assert_eq!(l.credit, "Spicy Lyrics · synced by bo, uploaded by ada");
        assert_eq!(
            l.credit_url.as_deref(),
            Some("https://spicylyrics.org/u/ada")
        );
    }

    #[test]
    fn line_and_static_types() {
        let r = json!({"Body": {"Type": "Line", "source": "apple_music", "Content": [
            {"Type": "Vocal", "Text": "One", "StartTime": 0.5}, {"Type": "Vocal", "Text": "Two"}]}});
        let l = spicy_lyrics("t", &r);
        assert_eq!(got(&l), [(500, "One"), (500, "Two")]);
        assert_eq!(l.credit, "Apple Music via Spicy Lyrics");
        let r = json!({"Body": {"Type": "Static", "source": "unknown",
            "Lines": [{"Text": "One"}, {"Text": ""}, {"Text": "Two"}]}});
        let l = spicy_lyrics("t", &r);
        assert!(!l.synced && l.lines.len() == 3);
        for odd in [json!({}), json!(null), json!({"Body": {"Content": "x"}})] {
            assert_eq!(spicy_lyrics("t", &odd).state, "none");
        }
    }

    #[test]
    fn only_the_same_recording_matches() {
        let r = |tier: &str, id: &str| json!({"Body": {"results": [{"id": id, "tier": tier}]}});
        assert_eq!(spicy_match(&r("exact", "abc1")).as_deref(), Some("abc1"));
        assert_eq!(spicy_match(&r("version", "abc1")), None);
        assert_eq!(spicy_match(&r("exact", "../me?x=1")), None);
        assert_eq!(spicy_match(&json!({"Body": {"results": []}})), None);
    }
}
