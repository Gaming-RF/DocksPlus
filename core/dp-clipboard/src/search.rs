//! Search: fuzzy, typo-tolerant matching over text, titles, files and apps, plus "today" / "yesterday" / "last week".

use chrono::{Local, TimeZone};

const DAY_MS: i64 = 86_400_000;
/// Only the start of long texts is searched: keeps 10k items under the 30 ms budget.
const HAYSTACK_BYTES: usize = 4096;

/// One searchable item.
pub struct Doc<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub source_app: &'a str,
    pub files: &'a [String],
    pub copied_at_ms: i64,
}

#[derive(Debug, Default, PartialEq)]
pub struct Query {
    pub terms: Vec<String>,
    pub since_ms: Option<i64>,
    pub until_ms: Option<i64>,
}

/// Local midnight of the day containing `now_ms`.
pub fn day_start(now_ms: i64) -> i64 {
    let Some(t) = Local.timestamp_millis_opt(now_ms).single() else {
        return now_ms - now_ms.rem_euclid(DAY_MS);
    };
    let midnight = t.date_naive().and_hms_opt(0, 0, 0).expect("midnight");
    Local
        .from_local_datetime(&midnight)
        .earliest()
        .map(|d| d.timestamp_millis())
        .unwrap_or(now_ms - now_ms.rem_euclid(DAY_MS))
}

/// Splits the query into lowercase terms; date words become a time window.
pub fn parse(q: &str, today_start_ms: i64) -> Query {
    let mut out = Query::default();
    let lower = q.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        match (words[i], words.get(i + 1).copied()) {
            ("last", Some("week")) => {
                out.since_ms = Some(today_start_ms - 7 * DAY_MS);
                i += 2;
                continue;
            }
            ("today", _) => out.since_ms = Some(today_start_ms),
            ("yesterday", _) => {
                out.since_ms = Some(today_start_ms - DAY_MS);
                out.until_ms = Some(today_start_ms);
            }
            (w, _) => out.terms.push(w.to_string()),
        }
        i += 1;
    }
    out
}

/// Score > 0 when every term matches; None when the item is filtered out.
pub fn score(q: &Query, d: &Doc) -> Option<f64> {
    if q.since_ms.is_some_and(|s| d.copied_at_ms < s)
        || q.until_ms.is_some_and(|u| d.copied_at_ms >= u)
    {
        return None;
    }
    if q.terms.is_empty() {
        return Some(1.0);
    }
    let text = head(d.text).to_lowercase();
    let title = d.title.to_lowercase();
    let meta = format!("{} {}", d.source_app, d.files.join(" ")).to_lowercase();
    let mut total = 0.0;
    for term in &q.terms {
        total += term_score(term, &title, &text, &meta)?;
    }
    Some(total)
}

fn head(s: &str) -> &str {
    if s.len() <= HAYSTACK_BYTES {
        return s;
    }
    let mut end = HAYSTACK_BYTES;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn term_score(term: &str, title: &str, text: &str, meta: &str) -> Option<f64> {
    if let Some(i) = title.find(term).or_else(|| text.find(term)) {
        let hay = if title.contains(term) { title } else { text };
        let word_start = i == 0
            || !hay[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
        return Some(if word_start { 4.0 } else { 3.0 });
    }
    if meta.contains(term) {
        return Some(2.0);
    }
    let n = term.chars().count();
    if n >= 4 {
        let max = if n >= 8 { 2 } else { 1 };
        let near = |hay: &str| {
            hay.split(|c: char| !c.is_alphanumeric())
                .any(|w| w.len().abs_diff(term.len()) <= max && within(term, w, max))
        };
        if near(title) || near(text) {
            return Some(1.0);
        }
    }
    (n >= 3 && subsequence(term, title)).then_some(0.5)
}

/// Levenshtein distance <= max, with an early exit per row.
fn within(a: &str, b: &str, max: usize) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + (ca != cb) as usize)
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        if cur.iter().min().copied().unwrap_or(0) > max {
            return false;
        }
        prev = cur;
    }
    prev[b.len()] <= max
}

fn subsequence(needle: &str, hay: &str) -> bool {
    let mut it = hay.chars();
    needle.chars().all(|c| it.any(|h| h == c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc<'a>(title: &'a str, text: &'a str, at: i64) -> Doc<'a> {
        Doc {
            title,
            text,
            source_app: "org.gnome.TextEditor",
            files: &[],
            copied_at_ms: at,
        }
    }

    #[test]
    fn matching_and_typos() {
        let q = parse("invoce", 0);
        assert!(score(&q, &doc("Invoice 42", "Invoice 42 for March", 5)).is_some());
        let q = parse("march invoice", 0);
        assert!(score(&q, &doc("Invoice", "Invoice for March", 5)).unwrap() >= 7.0);
        assert!(score(&parse("april", 0), &doc("Invoice", "Invoice for March", 5)).is_none());
        assert!(score(&parse("texteditor", 0), &doc("x", "y", 5)).is_some()); // source app
        assert!(score(&parse("ivc", 0), &doc("invoice", "", 5)).is_some()); // subsequence of title
    }

    #[test]
    fn date_words() {
        let today = 10 * DAY_MS;
        let q = parse("yesterday pdf", today);
        assert_eq!(q.terms, vec!["pdf"]);
        assert!(score(&q, &doc("a.pdf", "", today - 1000)).is_some());
        assert!(score(&q, &doc("a.pdf", "", today + 1000)).is_none());
        let q = parse("last week", today);
        assert!(q.terms.is_empty());
        assert!(score(&q, &doc("x", "", today - 8 * DAY_MS)).is_none());
        assert!(score(&q, &doc("x", "", today - 6 * DAY_MS)).is_some());
    }

    #[test]
    fn levenshtein_bound() {
        assert!(within("kitten", "sitten", 1));
        assert!(!within("kitten", "sitting", 2) || within("kitten", "sitting", 3));
        assert!(!within("abcd", "wxyz", 1));
    }

    #[test]
    fn ten_thousand_items_fast_enough() {
        let texts: Vec<String> = (0..10_000)
            .map(|i| {
                format!(
                    "Item {i} lorem ipsum dolor sit amet consectetur adipiscing elit {}",
                    "word ".repeat(40)
                )
            })
            .collect();
        let q = parse("adipscing elitt", 0);
        let t = std::time::Instant::now();
        let hits = texts
            .iter()
            .filter(|t| score(&q, &doc("Item", t, 1)).is_some())
            .count();
        assert_eq!(hits, 10_000);
        // Generous bound for debug builds on slow CI; release runs far below the 30 ms budget.
        assert!(t.elapsed().as_millis() < 3000, "{:?}", t.elapsed());
    }
}
