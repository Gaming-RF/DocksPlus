//! Screen time maths: app categories (catalog/app-categories.toml) and sums of focus stretches by app, category, day.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// One stretch an app had focus.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Use {
    pub app_id: String,
    pub name: String,
    pub category: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

#[derive(Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    #[serde(rename = "match")]
    pub matches: Vec<String>,
    pub work: bool,
}

#[derive(Deserialize)]
struct File {
    category: Vec<Category>,
}

pub fn categories() -> &'static [Category] {
    static C: OnceLock<Vec<Category>> = OnceLock::new();
    C.get_or_init(|| {
        toml::from_str::<File>(include_str!("../../../catalog/app-categories.toml"))
            .expect("app-categories.toml")
            .category
    })
}

/// Desktop-file Categories ("Development;IDE;") -> our category id.
pub fn category(desktop: &str) -> &'static str {
    let have: Vec<&str> = desktop
        .split(';')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    categories()
        .iter()
        .find(|c| c.matches.iter().any(|m| have.contains(&m.as_str())))
        .map_or("other", |c| c.id.as_str())
}

pub fn category_name(id: &str) -> &'static str {
    categories()
        .iter()
        .find(|c| c.id == id)
        .map_or("Other", |c| c.name.as_str())
}

pub fn is_work(id: &str) -> bool {
    categories().iter().any(|c| c.id == id && c.work)
}

/// Milliseconds of `u` inside [a, b).
pub fn clip(u: &Use, a: i64, b: i64) -> i64 {
    (u.end_ms.min(b) - u.start_ms.max(a)).max(0)
}

pub fn total(list: &[Use], a: i64, b: i64) -> i64 {
    list.iter().map(|u| clip(u, a, b)).sum()
}

/// (app_id, name, category, ms) in [a, b), most used first.
pub fn per_app(list: &[Use], a: i64, b: i64) -> Vec<(String, String, String, i64)> {
    let mut m: BTreeMap<&str, (String, String, i64)> = BTreeMap::new();
    for u in list {
        let e = m
            .entry(&u.app_id)
            .or_insert_with(|| (u.name.clone(), u.category.clone(), 0));
        e.0.clone_from(&u.name); // latest name wins
        e.2 += clip(u, a, b);
    }
    let mut out: Vec<_> = m
        .into_iter()
        .filter(|(_, v)| v.2 > 0)
        .map(|(id, (name, cat, ms))| (id.to_string(), name, cat, ms))
        .collect();
    out.sort_by(|x, y| y.3.cmp(&x.3).then_with(|| x.1.cmp(&y.1)));
    out
}

/// (category id, ms) in [a, b), largest first.
pub fn per_category(list: &[Use], a: i64, b: i64) -> Vec<(String, i64)> {
    let mut m: BTreeMap<&str, i64> = BTreeMap::new();
    for u in list {
        *m.entry(&u.category).or_default() += clip(u, a, b);
    }
    let mut out: Vec<_> = m
        .into_iter()
        .filter(|(_, ms)| *ms > 0)
        .map(|(c, ms)| (c.to_string(), ms))
        .collect();
    out.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
    out
}

/// Runs of use in [a, b) where gaps are shorter than `gap_ms`: (start, end, ms used), in order.
pub fn runs(
    list: &[Use],
    a: i64,
    b: i64,
    gap_ms: i64,
    keep: impl Fn(&Use) -> bool,
) -> Vec<(i64, i64, i64)> {
    let mut spans: Vec<(i64, i64)> = list
        .iter()
        .filter(|u| keep(u) && clip(u, a, b) > 0)
        .map(|u| (u.start_ms.max(a), u.end_ms.min(b)))
        .collect();
    spans.sort();
    let mut out: Vec<(i64, i64, i64)> = vec![];
    for (s, e) in spans {
        match out.last_mut() {
            Some(last) if s - last.1 < gap_ms => {
                last.2 += (e - s.max(last.1)).max(0);
                last.1 = last.1.max(e);
            }
            _ => out.push((s, e, e - s)),
        }
    }
    out
}

/// "3 h 12 min", "45 min", "under a minute".
pub fn dur(ms: i64) -> String {
    let m = ms / 60_000;
    match m {
        0 => "under a minute".into(),
        m if m < 60 => format!("{m} min"),
        m if m % 60 == 0 => format!("{} h", m / 60),
        m => format!("{} h {} min", m / 60, m % 60),
    }
}

/// "3h 12m" for tight places (bars, lists).
pub fn short(ms: i64) -> String {
    let m = ms / 60_000;
    if m < 60 {
        format!("{m}m")
    } else {
        format!("{}h {:02}m", m / 60, m % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(app: &str, cat: &str, s: i64, e: i64) -> Use {
        Use {
            app_id: app.into(),
            name: app.into(),
            category: cat.into(),
            start_ms: s,
            end_ms: e,
        }
    }

    #[test]
    fn categories_and_sums() {
        assert_eq!(category("GTK;Development;IDE;"), "dev");
        assert_eq!(category("Network;WebBrowser;"), "web");
        assert_eq!(category(""), "other");
        assert!(is_work("dev") && !is_work("web") && !is_work("other"));
        let l = [
            u("a", "dev", 0, 100),
            u("b", "web", 100, 130),
            u("a", "dev", 200, 300),
        ];
        assert_eq!(
            per_app(&l, 50, 1000)[0],
            ("a".into(), "a".into(), "dev".into(), 150)
        );
        assert_eq!(
            per_category(&l, 0, 1000),
            [("dev".to_string(), 200), ("web".to_string(), 30)]
        );
        assert_eq!(
            runs(&l, 0, 1000, 50, |_| true),
            [(0, 130, 130), (200, 300, 100)]
        );
        assert_eq!(
            runs(&l, 0, 1000, 101, |x| x.category == "dev"),
            [(0, 300, 200)]
        );
        assert_eq!(
            (dur(3_720_000), short(3_720_000), dur(1_000)),
            ("1 h 2 min".into(), "1h 02m".into(), "under a minute".into())
        );
    }
}
