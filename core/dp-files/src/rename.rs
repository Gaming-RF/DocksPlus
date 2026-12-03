//! Batch rename planner: a pattern ({name} {ext} {n} {n:03} {date}) or find/replace (plain or regex) -> checked (from, to) pairs.

use std::collections::HashSet;
use std::path::PathBuf;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    /// Tokens: {name} (stem), {ext}, {n} / {n:03} (counter from `start`), {date} (modified, YYYY-MM-DD).
    Pattern { pattern: String, start: u32 },
    Replace {
        find: String,
        with: String,
        regex: bool,
        case_sensitive: bool,
    },
}

/// A planned rename; `problem` explains why this row cannot run (the whole plan is refused while any has one).
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub from: PathBuf,
    pub to: PathBuf,
    pub problem: Option<String>,
}

fn split(name: &str) -> (&str, &str) {
    match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, e),
        _ => (name, ""),
    }
}

fn counter(p: &str, n: u32) -> Option<String> {
    let spec = p.strip_prefix("n")?;
    match spec.strip_prefix(':') {
        None if spec.is_empty() => Some(n.to_string()),
        Some(w) => Some(format!(
            "{n:0width$}",
            width = w
                .trim_start_matches('0')
                .parse::<usize>()
                .ok()
                .or(Some(w.len()))?
        )),
        _ => None,
    }
}

fn apply_pattern(pattern: &str, name: &str, n: u32, date: &str) -> Result<String> {
    let (stem, ext) = split(name);
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let j = rest[i..]
            .find('}')
            .ok_or_else(|| Error::Invalid("a { is not closed".into()))?
            + i;
        let token = &rest[i + 1..j];
        match token {
            "name" => out.push_str(stem),
            "ext" => out.push_str(ext),
            "date" => out.push_str(date),
            t => out.push_str(
                &counter(t, n).ok_or_else(|| Error::Invalid(format!("unknown token {{{t}}}")))?,
            ),
        }
        rest = &rest[j + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Plans renames for `files` (in the order given) with their modified dates (YYYY-MM-DD).
pub fn plan(files: &[(PathBuf, String)], rule: &Rule) -> Result<Vec<Planned>> {
    let re = match rule {
        Rule::Replace {
            find,
            regex: true,
            case_sensitive,
            ..
        } => Some(
            regex::RegexBuilder::new(find)
                .case_insensitive(!case_sensitive)
                .build()
                .map_err(|e| Error::Invalid(e.to_string()))?,
        ),
        Rule::Replace {
            find,
            regex: false,
            case_sensitive,
            ..
        } => Some(
            regex::RegexBuilder::new(&regex::escape(find))
                .case_insensitive(!case_sensitive)
                .build()
                .map_err(|e| Error::Invalid(e.to_string()))?,
        ),
        Rule::Pattern { .. } => None,
    };
    let mut out = vec![];
    for (i, (from, date)) in files.iter().enumerate() {
        let name = from
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let new = match rule {
            Rule::Pattern { pattern, start } => {
                apply_pattern(pattern, &name, start + i as u32, date)?
            }
            Rule::Replace {
                with, regex: true, ..
            } => re
                .as_ref()
                .unwrap()
                .replace_all(&name, with.as_str())
                .into_owned(),
            // Plain mode: "$1" in the new text is literal.
            Rule::Replace { with, .. } => re
                .as_ref()
                .unwrap()
                .replace_all(&name, regex::NoExpand(with))
                .into_owned(),
        };
        let bad = if new.is_empty() || new == "." || new == ".." {
            Some("empty name".to_string())
        } else if new.contains('/') || new.contains('\0') {
            Some("names cannot contain /".to_string())
        } else {
            None
        };
        let to = if bad.is_some() {
            from.clone()
        } else {
            from.with_file_name(&new)
        };
        out.push(Planned {
            to,
            from: from.clone(),
            problem: bad,
        });
    }
    check(&mut out);
    Ok(out)
}

/// Marks names that clash with each other or would overwrite a file not being renamed (bad names are marked by plan()).
fn check(plan: &mut [Planned]) {
    let sources: HashSet<PathBuf> = plan.iter().map(|p| p.from.clone()).collect();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut dupes: HashSet<PathBuf> = HashSet::new();
    for p in plan.iter() {
        if !seen.insert(p.to.clone()) {
            dupes.insert(p.to.clone());
        }
    }
    for p in plan.iter_mut() {
        if p.problem.is_some() {
            continue; // set by plan(): bad name
        }
        p.problem = if dupes.contains(&p.to) {
            Some("two files would get this name".into())
        } else if p.to != p.from && p.to.symlink_metadata().is_ok() && !sources.contains(&p.to) {
            Some("a file with this name exists".into())
        } else {
            None
        };
    }
}

/// The pairs to run: only real changes, and only when nothing has a problem.
pub fn runnable(plan: &[Planned]) -> Result<Vec<(PathBuf, PathBuf)>> {
    if let Some(p) = plan.iter().find(|p| p.problem.is_some()) {
        return Err(Error::Invalid(format!(
            "{}: {}",
            p.from.display(),
            p.problem.as_ref().unwrap()
        )));
    }
    Ok(plan
        .iter()
        .filter(|p| p.from != p.to)
        .map(|p| (p.from.clone(), p.to.clone()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Vec<(PathBuf, String)> {
        names
            .iter()
            .map(|n| (PathBuf::from(format!("/x/{n}")), "2026-12-02".to_string()))
            .collect()
    }

    #[test]
    fn patterns_counters_and_dates() {
        let rule = Rule::Pattern {
            pattern: "Trip {date} {n:03}.{ext}".into(),
            start: 1,
        };
        let p = plan(&files(&["a.JPG", "b.jpg"]), &rule).unwrap();
        assert_eq!(p[0].to, PathBuf::from("/x/Trip 2026-12-02 001.JPG"));
        assert_eq!(p[1].to, PathBuf::from("/x/Trip 2026-12-02 002.jpg"));
        assert!(plan(
            &files(&["a"]),
            &Rule::Pattern {
                pattern: "{bogus}".into(),
                start: 1
            }
        )
        .is_err());
    }

    #[test]
    fn replace_plain_and_regex_and_clashes() {
        let dollar = Rule::Replace {
            find: "a".into(),
            with: "$1".into(),
            regex: false,
            case_sensitive: true,
        };
        assert_eq!(
            plan(&files(&["a.txt"]), &dollar).unwrap()[0].to,
            PathBuf::from("/x/$1.txt"),
            "plain = literal"
        );
        let plain = Rule::Replace {
            find: "IMG_".into(),
            with: "".into(),
            regex: false,
            case_sensitive: false,
        };
        let p = plan(&files(&["img_1.png", "IMG_2.png"]), &plain).unwrap();
        assert_eq!(p[0].to, PathBuf::from("/x/1.png"));
        let re = Rule::Replace {
            find: r"(\d+)".into(),
            with: "#$1".into(),
            regex: true,
            case_sensitive: true,
        };
        assert_eq!(
            plan(&files(&["v12.txt"]), &re).unwrap()[0].to,
            PathBuf::from("/x/v#12.txt")
        );
        let clash = Rule::Pattern {
            pattern: "same.txt".into(),
            start: 1,
        };
        let p = plan(&files(&["a", "b"]), &clash).unwrap();
        assert!(p.iter().all(|x| x.problem.is_some()));
        assert!(runnable(&p).is_err());
        let empty = Rule::Replace {
            find: ".*".into(),
            with: "".into(),
            regex: true,
            case_sensitive: true,
        };
        assert!(plan(&files(&["a"]), &empty).unwrap()[0].problem.is_some());
    }
}
