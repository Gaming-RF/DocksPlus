//! dp-clipboard: pure clipboard logic (no I/O): judge a copy (skip / kind / secret), search, transforms, colours.

pub mod classify;
pub mod colour;
pub mod guard;
pub mod search;
pub mod secrets;
pub mod transforms;
pub mod url_clean;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

pub use classify::Kind;
pub use secrets::Secret;

/// Sensitive copies are forgotten this long after they were copied.
pub const SECRET_TTL_MS: i64 = 10 * 60 * 1000;
/// Images larger than this are not stored.
pub const MAX_BLOB_BYTES: usize = 20 * 1024 * 1024;
/// Text beyond this is cut (a 1 MB copy is still searchable from its start).
pub const MAX_TEXT_BYTES: usize = 1024 * 1024;

/// What a shell saw on the clipboard. Exactly one of text / files / image is the main content.
#[derive(Debug, Clone, Default)]
pub struct Capture<'a> {
    pub text: Option<&'a str>,
    pub files: &'a [String],
    pub has_image: bool,
    /// MIME types / pasteboard types offered by the source.
    pub types: &'a [String],
    /// App id, bundle id or window class of the app that copied.
    pub source_app: &'a str,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// Never stored; the reason is for logs only (never the content).
    Skip(&'static str),
    Keep {
        kind: Kind,
        title: String,
        secret: Option<Secret>,
    },
}

/// Decide whether and how to keep a copy.
pub fn judge(c: &Capture) -> Verdict {
    if let Some(why) = guard::refuse(c.source_app, c.types) {
        return Verdict::Skip(why);
    }
    let text = c.text.filter(|t| !t.trim().is_empty());
    if text.is_none() && c.files.is_empty() && !c.has_image {
        return Verdict::Skip("empty");
    }
    let kind = classify::kind(text, c.files, c.has_image);
    let secret = match (kind, text) {
        (Kind::Text | Kind::Code, Some(t)) => secrets::detect(t),
        _ => None,
    };
    Verdict::Keep {
        kind,
        title: classify::title(text, c.files, kind),
        secret,
    }
}

/// Content hash used to spot duplicates and to name image blobs.
pub fn digest(parts: &[&[u8]]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Cut text to `MAX_TEXT_BYTES` on a char boundary.
pub fn clamp_text(s: &str) -> &str {
    if s.len() <= MAX_TEXT_BYTES {
        return s;
    }
    let mut end = MAX_TEXT_BYTES;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// PNG width/height from the IHDR chunk; None if not a PNG.
pub fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || &b[..8] != b"\x89PNG\r\n\x1a\n" || &b[12..16] != b"IHDR" {
        return None;
    }
    let be = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    Some((be(16), be(20)))
}

#[derive(Deserialize)]
pub struct TransformDef {
    pub id: String,
    pub name: String,
    pub kinds: Vec<String>,
}

#[derive(Deserialize)]
pub struct Catalog {
    pub password_managers: Vec<String>,
    pub concealed_types: Vec<String>,
    pub tracking_params: Vec<String>,
    pub transform: Vec<TransformDef>,
}

/// catalog/clipboard.toml, parsed once.
pub fn catalog() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| {
        toml::from_str(include_str!("../../../catalog/clipboard.toml"))
            .expect("catalog/clipboard.toml")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_manager_copies_are_never_kept() {
        for app in [
            "org.keepassxc.KeePassXC",
            "1Password",
            "Bitwarden",
            "com.bitwarden.desktop",
        ] {
            let c = Capture {
                text: Some("hunter2"),
                source_app: app,
                ..Default::default()
            };
            assert!(matches!(judge(&c), Verdict::Skip(_)), "{app}");
        }
        let types = vec![
            "text/plain".to_string(),
            "x-kde-passwordManagerHint".to_string(),
        ];
        let c = Capture {
            text: Some("hunter2"),
            types: &types,
            source_app: "firefox",
            ..Default::default()
        };
        assert!(matches!(judge(&c), Verdict::Skip(_)));
    }

    #[test]
    fn keeps_text_and_flags_secrets() {
        let c = Capture {
            text: Some("482913"),
            source_app: "org.gnome.Fractal",
            ..Default::default()
        };
        let Verdict::Keep { kind, secret, .. } = judge(&c) else {
            panic!()
        };
        assert_eq!(kind, Kind::Text);
        assert_eq!(secret, Some(Secret::Otp));
        let blank = Capture {
            text: Some("  \n"),
            ..Default::default()
        };
        assert_eq!(judge(&blank), Verdict::Skip("empty"));
    }

    #[test]
    fn png_header() {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend(640u32.to_be_bytes());
        b.extend(480u32.to_be_bytes());
        assert_eq!(png_size(&b), Some((640, 480)));
        assert_eq!(png_size(b"GIF89a"), None);
    }

    #[test]
    fn clamp_keeps_char_boundary() {
        let s = "é".repeat(MAX_TEXT_BYTES); // 2 bytes each
        assert!(clamp_text(&s).len() <= MAX_TEXT_BYTES);
    }
}
