//! Transforms (⌘K): text in, text out, one per catalog/clipboard.toml `transform` id.

use base64::Engine;

use crate::{catalog, colour, url_clean, Kind};

#[derive(Debug, PartialEq)]
pub enum TransformError {
    Unknown(String),
    NotFor(&'static str),
    Failed(String),
}

/// Transform ids that apply to an item of `kind`, in menu order.
pub fn for_kind(kind: Kind) -> Vec<&'static str> {
    catalog()
        .transform
        .iter()
        .filter(|t| {
            let any = matches!(kind, Kind::Text | Kind::Code | Kind::Link | Kind::Colour)
                && t.kinds.iter().any(|k| k == "any");
            any || t.kinds.iter().any(|k| k == kind.as_str())
        })
        .map(|t| t.id.as_str())
        .collect()
}

pub fn apply(id: &str, kind: Kind, text: &str) -> Result<String, TransformError> {
    if !catalog().transform.iter().any(|t| t.id == id) {
        return Err(TransformError::Unknown(id.to_string()));
    }
    if !for_kind(kind).contains(&id) {
        return Err(TransformError::NotFor(kind.as_str()));
    }
    let fail = |e: String| TransformError::Failed(e);
    let lines = || text.lines().collect::<Vec<_>>();
    Ok(match id {
        "upper" => text.to_uppercase(),
        "lower" => text.to_lowercase(),
        "title" => title_case(text),
        "trim" => text
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        "sort_lines" => {
            let mut l = lines();
            l.sort_by_key(|s| s.to_lowercase());
            l.join("\n")
        }
        "dedupe_lines" => {
            let mut seen = std::collections::HashSet::new();
            lines()
                .into_iter()
                .filter(|l| seen.insert(*l))
                .collect::<Vec<_>>()
                .join("\n")
        }
        "quote" => format!("\"{}\"", text.replace('"', "\\\"")),
        "unquote" => {
            let t = text.trim();
            let q = ['"', '\'', '`', '“', '”', '‘', '’'];
            t.trim_start_matches(q)
                .trim_end_matches(q)
                .replace("\\\"", "\"")
        }
        "url_encode" => url_encode(text),
        "url_decode" => {
            url_decode(text).ok_or_else(|| fail("not valid percent-encoding".into()))?
        }
        "base64_encode" => base64::engine::general_purpose::STANDARD.encode(text),
        "base64_decode" => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text.trim())
                .map_err(|e| fail(e.to_string()))?;
            String::from_utf8(bytes).map_err(|_| fail("decoded bytes are not text".into()))?
        }
        "json_format" | "json_minify" => {
            let v: serde_json::Value =
                serde_json::from_str(text).map_err(|e| fail(e.to_string()))?;
            let out = if id == "json_format" {
                serde_json::to_string_pretty(&v)
            } else {
                serde_json::to_string(&v)
            };
            out.map_err(|e| fail(e.to_string()))?
        }
        "strip_tracking" => url_clean::strip(text.trim()),
        "colour_hex" | "colour_rgb" | "colour_hsl" | "colour_oklch" => {
            let c = colour::parse(text).ok_or_else(|| fail("not a colour".into()))?;
            match id {
                "colour_hex" => colour::to_hex(c),
                "colour_rgb" => colour::to_rgb(c),
                "colour_hsl" => colour::to_hsl(c),
                _ => colour::to_oklch(c),
            }
        }
        "md_plain" => md_plain(text),
        other => return Err(TransformError::Unknown(other.to_string())),
    })
}

fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            start = false;
        } else {
            out.extend(c.to_lowercase());
            if c.is_whitespace() || c == '-' {
                start = true;
            }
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

fn url_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                out.push(u8::from_str_radix(h, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Markdown -> plain: drops heading/quote/list markers, emphasis, code fences; links keep their text.
fn md_plain(s: &str) -> String {
    let mut out = vec![];
    for line in s.lines() {
        let t = line.trim_start();
        if t.starts_with("```") {
            continue;
        }
        let t = t
            .trim_start_matches('#')
            .trim_start_matches('>')
            .trim_start();
        let t = ["- ", "* ", "+ "]
            .iter()
            .find_map(|m| t.strip_prefix(m))
            .unwrap_or(t);
        out.push(inline_md(t));
    }
    out.join("\n")
}

fn inline_md(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let (before, after) = rest.split_at(i);
        out.push_str(before);
        match after
            .find("](")
            .and_then(|j| after[j..].find(')').map(|k| (j, j + k)))
        {
            Some((j, end)) => {
                out.push_str(&after[1..j]);
                rest = &after[end + 1..];
            }
            None => {
                out.push('[');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    let out = out
        .replace("![", "[")
        .replace("**", "")
        .replace("__", "")
        .replace('`', "");
    out.replace('*', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str, s: &str) -> String {
        apply(id, Kind::Text, s).unwrap()
    }

    #[test]
    fn every_catalog_transform_is_implemented() {
        for d in &catalog().transform {
            let kind = match d.kinds[0].as_str() {
                "any" => Kind::Text,
                k => Kind::parse(k).unwrap(),
            };
            let sample = match kind {
                Kind::Link => "https://a.b/?utm_source=x",
                Kind::Colour => "#ff8800",
                _ => "{\"a\":1}",
            };
            let r = apply(&d.id, kind, sample);
            assert!(
                !matches!(r, Err(TransformError::Unknown(_))),
                "{} not implemented",
                d.id
            );
        }
    }

    #[test]
    fn text_transforms() {
        assert_eq!(t("title", "hello wORLD-wide"), "Hello World-Wide");
        assert_eq!(t("trim", "  a  \n  b "), "a\nb");
        assert_eq!(t("sort_lines", "b\nA\nc"), "A\nb\nc");
        assert_eq!(t("dedupe_lines", "a\nb\na"), "a\nb");
        assert_eq!(t("unquote", "\"hi\""), "hi");
        assert_eq!(t("url_encode", "a b&c"), "a%20b%26c");
        assert_eq!(t("url_decode", "a%20b+c"), "a b c");
        assert_eq!(t("base64_decode", &t("base64_encode", "héllo")), "héllo");
        assert_eq!(t("json_minify", "{ \"a\" : [1, 2] }"), "{\"a\":[1,2]}");
        assert_eq!(
            t("md_plain", "# Title\n- **bold** [link](http://x) `code`"),
            "Title\nbold link code"
        );
        assert_eq!(
            apply("colour_rgb", Kind::Colour, "#000").unwrap(),
            "rgb(0 0 0)"
        );
    }

    #[test]
    fn refusals() {
        assert_eq!(
            apply("nope", Kind::Text, "x"),
            Err(TransformError::Unknown("nope".into()))
        );
        assert_eq!(
            apply("strip_tracking", Kind::Text, "x"),
            Err(TransformError::NotFor("text"))
        );
        assert!(matches!(
            apply("json_format", Kind::Text, "{"),
            Err(TransformError::Failed(_))
        ));
        assert!(for_kind(Kind::Image).is_empty());
    }
}
