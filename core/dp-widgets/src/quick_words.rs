//! Dock Dictionary tile (offline): is a word in the system word list, and the closest words when it is not.

use crate::quick::{line, ToolLine};

/// Edit distance, giving up past `max` (cheap enough for a 100k-word list).
fn distance(a: &str, b: &str, max: usize) -> Option<usize> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != cb))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        if cur.iter().min().copied().unwrap_or(0) > max {
            return None;
        }
        prev = cur;
    }
    let d = prev[b.len()];
    (d <= max).then_some(d)
}

/// `words`: the word list, one per line. Empty when there is no list (the tile says so).
pub fn spell(input: &str, words: &str) -> Result<Vec<ToolLine>, String> {
    let w = input.trim().to_lowercase();
    if w.is_empty() {
        return Ok(vec![]);
    }
    if words.is_empty() {
        return Err("no word list here (install a words package, e.g. wamerican)".into());
    }
    if words.lines().any(|x| x.eq_ignore_ascii_case(&w)) {
        return Ok(vec![line("Spelled right", input.trim())]);
    }
    let mut near: Vec<(usize, &str)> = words
        .lines()
        .filter(|x| !x.contains('\''))
        .filter_map(|x| distance(&w, &x.to_lowercase(), 2).map(|d| (d, x)))
        .collect();
    near.sort();
    near.dedup_by(|a, b| a.1.eq_ignore_ascii_case(b.1));
    if near.is_empty() {
        return Err(format!(
            "\"{}\" is not in the word list, and nothing is close",
            input.trim()
        ));
    }
    Ok(near
        .into_iter()
        .take(8)
        .map(|(_, x)| line("Did you mean", x))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "receive\nrecipe\nreceiver\nhouse\nmouse\nhouse's\n";

    #[test]
    fn spells() {
        assert_eq!(spell("House", WORDS).unwrap()[0].label, "Spelled right");
        let s = spell("recieve", WORDS).unwrap();
        assert_eq!(s[0].value, "receive");
        assert!(spell("zzzzzzzz", WORDS).is_err());
        assert!(spell("x", "").is_err());
        assert_eq!(distance("kitten", "sitting", 3), Some(3));
        assert_eq!(distance("a", "abcd", 2), None);
    }
}
