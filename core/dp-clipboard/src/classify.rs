//! Classify: what a copy is (text, link, image, file, colour, code) and its one-line title.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Link,
    Image,
    File,
    Colour,
    Code,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Link => "link",
            Kind::Image => "image",
            Kind::File => "file",
            Kind::Colour => "colour",
            Kind::Code => "code",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "text" => Kind::Text,
            "link" => Kind::Link,
            "image" => Kind::Image,
            "file" => Kind::File,
            "colour" => Kind::Colour,
            "code" => Kind::Code,
            _ => return None,
        })
    }
}

pub fn kind(text: Option<&str>, files: &[String], has_image: bool) -> Kind {
    if !files.is_empty() {
        return Kind::File;
    }
    if has_image {
        return Kind::Image;
    }
    let t = text.unwrap_or("").trim();
    if is_link(t) {
        Kind::Link
    } else if crate::colour::parse(t).is_some() {
        Kind::Colour
    } else if looks_like_code(t) {
        Kind::Code
    } else {
        Kind::Text
    }
}

pub fn is_link(t: &str) -> bool {
    if t.is_empty() || t.contains(char::is_whitespace) {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    ["http://", "https://", "ftp://", "mailto:", "file://"]
        .iter()
        .any(|p| lower.starts_with(p) && lower.len() > p.len())
        || (lower.starts_with("www.") && lower[4..].contains('.'))
}

const CODE_WORDS: &[&str] = &[
    "fn ",
    "def ",
    "function ",
    "const ",
    "let ",
    "var ",
    "import ",
    "class ",
    "return ",
    "#include",
    "pub ",
    "if (",
    "for (",
    "} else",
    "=> ",
    "async ",
    "SELECT ",
    "struct ",
    "#!/",
];

/// At least two code signals, or a JSON object/array.
pub fn looks_like_code(t: &str) -> bool {
    if (t.starts_with('{') || t.starts_with('['))
        && serde_json::from_str::<serde_json::Value>(t).is_ok()
    {
        return t.len() > 2;
    }
    let mut signals = CODE_WORDS.iter().filter(|w| t.contains(*w)).count();
    let lines: Vec<&str> = t.lines().collect();
    if lines
        .iter()
        .filter(|l| l.trim_end().ends_with([';', '{', '}']))
        .count()
        >= 2
    {
        signals += 1;
    }
    if lines.len() >= 3
        && lines
            .iter()
            .filter(|l| l.starts_with("    ") || l.starts_with('\t'))
            .count()
            >= 2
    {
        signals += 1;
    }
    signals >= 2
}

/// First non-empty line (or file name), at most 80 chars.
pub fn title(text: Option<&str>, files: &[String], kind: Kind) -> String {
    let raw = match kind {
        Kind::File => {
            let first = files
                .first()
                .map(|f| f.trim_end_matches('/').rsplit('/').next().unwrap_or(f));
            let name = first.unwrap_or("").to_string();
            if files.len() > 1 {
                format!("{name} + {} more", files.len() - 1)
            } else {
                name
            }
        }
        Kind::Image => "Image".to_string(),
        _ => text
            .unwrap_or("")
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("")
            .to_string(),
    };
    if raw.chars().count() > 80 {
        raw.chars().take(79).collect::<String>() + "…"
    } else {
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(t: &str) -> Kind {
        kind(Some(t), &[], false)
    }

    #[test]
    fn kinds() {
        assert_eq!(k("https://example.com/a?b=1"), Kind::Link);
        assert_eq!(k("www.example.org"), Kind::Link);
        assert_eq!(k("see https://x.y here"), Kind::Text);
        assert_eq!(k("#ff8800"), Kind::Colour);
        assert_eq!(k("fn main() {\n    let x = 1;\n}"), Kind::Code);
        assert_eq!(k("{\"a\": 1}"), Kind::Code);
        assert_eq!(k("Let me know if you can come; thanks"), Kind::Text);
        assert_eq!(kind(None, &["/home/a/b.txt".into()], false), Kind::File);
        assert_eq!(kind(None, &[], true), Kind::Image);
    }

    #[test]
    fn titles() {
        assert_eq!(title(Some("\n  Hello  \nworld"), &[], Kind::Text), "Hello");
        let files = vec!["/a/b.txt".to_string(), "/a/c/".to_string()];
        assert_eq!(title(None, &files, Kind::File), "b.txt + 1 more");
        assert_eq!(
            title(Some(&"x".repeat(200)), &[], Kind::Text)
                .chars()
                .count(),
            80
        );
    }
}
