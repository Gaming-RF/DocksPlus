//! Background jobs developer widgets need (git status, URL checks, `gh api`, commands): which ones, from the options.

use crate::{opt, Options};

/// One job a face reads: the platform runs it off the core thread and caches the result for `ttl_s`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// git | http | gh | gh_contrib | shell
    pub kind: &'static str,
    pub arg: String,
    pub ttl_s: i64,
}

impl Job {
    pub fn key(&self) -> String {
        key(self.kind, &self.arg)
    }
}

pub fn key(kind: &str, arg: &str) -> String {
    format!("{kind}:{arg}")
}

/// Option values that list several things: one per line or comma-separated.
pub fn list(o: &Options, k: &str) -> Vec<String> {
    opt(o, k)
        .unwrap_or_default()
        .split(['\n', ','])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// Commands are one per line (they may hold commas).
pub fn commands(o: &Options) -> Vec<String> {
    opt(o, "commands")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// "owner/name" with GitHub's characters only.
pub fn valid_repo(r: &str) -> bool {
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    matches!(r.split_once('/'), Some((a, b)) if ok(a) && ok(b))
}

pub const REVIEWS: &str = "search/issues?q=is:open+is:pr+review-requested:@me&per_page=10";
pub const MY_PRS: &str = "search/issues?q=is:open+is:pr+author:@me&per_page=10";
pub const NOTIFICATIONS: &str = "notifications?per_page=20";

pub fn actions_path(repo: &str) -> String {
    format!("repos/{repo}/actions/runs?per_page=6")
}

/// The jobs one widget instance reads (periodic ones; commands run only when clicked).
pub fn for_widget(widget: &str, o: &Options) -> Vec<Job> {
    let job = |kind, arg: String, ttl_s| Job { kind, arg, ttl_s };
    match widget {
        "git" => list(o, "path")
            .into_iter()
            .filter(|p| p.starts_with('/'))
            .take(6)
            .map(|p| job("git", p, 30))
            .collect(),
        "endpoints" => list(o, "urls")
            .into_iter()
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
            .take(8)
            .map(|u| job("http", u, 60))
            .collect(),
        "github" => vec![
            job("gh", NOTIFICATIONS.into(), 120),
            job("gh", MY_PRS.into(), 120),
        ],
        "reviews" => vec![job("gh", REVIEWS.into(), 120)],
        "gh_actions" => opt(o, "repo")
            .filter(|r| valid_repo(r))
            .map(|r| vec![job("gh", actions_path(r), 90)])
            .unwrap_or_default(),
        "gh_contrib" => vec![job("gh_contrib", String::new(), 1800)],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_from_options() {
        let o = vec![("path".to_string(), "/a, relative ,/b".to_string())];
        let j = for_widget("git", &o);
        assert_eq!(
            j.iter().map(Job::key).collect::<Vec<_>>(),
            ["git:/a", "git:/b"]
        );
        assert!(valid_repo("rust-lang/rust.vim") && !valid_repo("a/b/c") && !valid_repo("a/b?x=1"));
        let o = vec![("repo".to_string(), "x/y&z".to_string())];
        assert!(for_widget("gh_actions", &o).is_empty());
        let o = vec![(
            "commands".to_string(),
            "make test, lint\n\n uptime ".to_string(),
        )];
        assert_eq!(commands(&o), ["make test, lint", "uptime"]);
    }
}
