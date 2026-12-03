//! Dock quick tools on text: Generator (passwords, PINs, UUIDs), Text Tools (cases, counts, Base64, URL), QR Code, Emoji.

use serde::Deserialize;

use crate::quick::{line, ToolLine};

const WORDS: &str = "abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const SYMBOLS: &str = "!@#$%^&*-_=+?";
/// Longest text the QR tool encodes (a QR code holds ~2900 bytes at low correction; keep it scannable).
const MAX_QR: usize = 1200;

/// Bytes from `random`, cycled through a mixer so a short buffer still gives distinct picks.
struct Pool<'a> {
    bytes: &'a [u8],
    at: usize,
    state: u64,
}

impl Pool<'_> {
    fn next(&mut self) -> u64 {
        let b = self
            .bytes
            .get(self.at % self.bytes.len().max(1))
            .copied()
            .unwrap_or(0) as u64;
        self.at += 1;
        // splitmix64 step folded with the next random byte
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15 ^ b);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn pick(&mut self, from: &str) -> char {
        let cs: Vec<char> = from.chars().collect();
        cs[(self.next() % cs.len() as u64) as usize]
    }
}

/// "" = one of each; "password 24", "pin 6", "uuid".
pub fn generate(input: &str, random: &[u8]) -> Vec<ToolLine> {
    let mut p = Pool {
        bytes: random,
        at: 0,
        state: random
            .iter()
            .fold(0u64, |a, b| a.rotate_left(8) ^ *b as u64),
    };
    let mut words = input.split_whitespace();
    let kind = words.next().unwrap_or("").to_lowercase();
    let n: Option<usize> = words
        .next()
        .and_then(|w| w.parse().ok())
        .map(|n: usize| n.clamp(4, 128));
    let password = |p: &mut Pool, n: usize| -> String {
        let all = format!("{WORDS}{SYMBOLS}");
        (0..n).map(|_| p.pick(&all)).collect()
    };
    let pin = |p: &mut Pool, n: usize| -> String { (0..n).map(|_| p.pick("0123456789")).collect() };
    let uuid = |p: &mut Pool| -> String {
        let mut b: Vec<u8> = (0..16).map(|_| p.next() as u8).collect();
        b[6] = (b[6] & 0x0f) | 0x40;
        b[8] = (b[8] & 0x3f) | 0x80;
        let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
        format!(
            "{}-{}-{}-{}-{}",
            &h[..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..]
        )
    };
    match kind.as_str() {
        "password" | "pw" => (0..3)
            .map(|_| line("Password", password(&mut p, n.unwrap_or(20))))
            .collect(),
        "pin" => (0..3)
            .map(|_| line("PIN", pin(&mut p, n.unwrap_or(6))))
            .collect(),
        "uuid" => (0..3).map(|_| line("UUID", uuid(&mut p))).collect(),
        _ => vec![
            line("Password", password(&mut p, 20)),
            line("PIN", pin(&mut p, 6)),
            line("UUID", uuid(&mut p)),
        ],
    }
}

fn words(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn cap(w: &str) -> String {
    let mut c = w.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn base64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for ch in b.chunks(3) {
        let n = ch
            .iter()
            .enumerate()
            .fold(0u32, |a, (i, x)| a | (*x as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= ch.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn text_tools(s: &str) -> Vec<ToolLine> {
    if s.is_empty() {
        return vec![];
    }
    let w = words(s);
    let camel: String = w
        .iter()
        .enumerate()
        .map(|(i, x)| if i == 0 { x.clone() } else { cap(x) })
        .collect();
    vec![
        line(
            "Counts",
            format!(
                "{} chars · {} words · {} lines",
                s.chars().count(),
                s.split_whitespace().count(),
                s.lines().count()
            ),
        ),
        line("UPPER", s.to_uppercase()),
        line("lower", s.to_lowercase()),
        line(
            "Title",
            w.iter().map(|x| cap(x)).collect::<Vec<_>>().join(" "),
        ),
        line("snake_case", w.join("_")),
        line("kebab-case", w.join("-")),
        line("camelCase", camel),
        line("Reversed", s.chars().rev().collect::<String>()),
        line("Base64", base64(s.as_bytes())),
        line("URL", url_encode(s)),
    ]
}

pub fn qr(s: &str) -> Result<Vec<String>, String> {
    if s.is_empty() {
        return Ok(vec![]);
    }
    if s.len() > MAX_QR {
        return Err(format!(
            "too long for a QR code ({} of {MAX_QR} bytes)",
            s.len()
        ));
    }
    let code = qrcode::QrCode::new(s.as_bytes()).map_err(|e| e.to_string())?;
    let w = code.width();
    let dark: Vec<bool> = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();
    Ok(dark
        .chunks(w)
        .map(|row| row.iter().map(|d| if *d { '#' } else { ' ' }).collect())
        .collect())
}

#[derive(Deserialize)]
struct Emoji {
    e: String,
    words: String,
}
#[derive(Deserialize)]
struct EmojiList {
    emoji: Vec<Emoji>,
}

/// Emoji whose words start with every query word (all of them when the query is empty), at most 40.
pub fn emoji(q: &str) -> Vec<ToolLine> {
    let list: EmojiList =
        toml::from_str(include_str!("../../../catalog/emoji.toml")).expect("catalog/emoji.toml");
    let q: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    list.emoji
        .into_iter()
        .filter(|e| {
            q.iter()
                .all(|w| e.words.split(' ').any(|x| x.starts_with(w.as_str())))
        })
        .take(40)
        .map(|e| line(e.words, e.e))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text() {
        let t = text_tools("helloWorld foo-bar");
        let get = |l: &str| t.iter().find(|x| x.label == l).unwrap().value.clone();
        assert_eq!(get("snake_case"), "hello_world_foo_bar");
        assert_eq!(get("camelCase"), "helloWorldFooBar");
        assert_eq!(get("Title"), "Hello World Foo Bar");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(url_encode("a b&c"), "a%20b%26c");
    }

    #[test]
    fn generator() {
        let g = generate("", &[1, 2, 3, 4]);
        assert_eq!(g[0].value.chars().count(), 20);
        assert_eq!(g[1].value.len(), 6);
        assert_eq!(g[2].value.len(), 36);
        assert_eq!(&g[2].value[14..15], "4");
        let p = generate("password 32", &[9; 32]);
        assert_eq!(p.len(), 3);
        assert!(p[0].value != p[1].value);
        assert_eq!(generate("pin 2", &[1])[0].value.len(), 4, "clamped to 4");
    }

    #[test]
    fn qr_and_emoji() {
        let q = qr("https://example.org").unwrap();
        assert_eq!(q.len(), q[0].chars().count());
        assert!(q.len() >= 21);
        assert!(qr(&"x".repeat(2000)).is_err());
        assert_eq!(emoji("thumbs up")[0].value, "👍");
        assert!(emoji("").len() == 40);
        assert!(emoji("zzzz").is_empty());
    }
}
