//! Widget job runners (blocking, run off the core thread): git status, URL checks, `gh api`, and the user's commands.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const GH_CONTRIB: &str =
    "query { viewer { contributionsCollection { contributionCalendar { totalContributions \
     weeks { contributionDays { contributionCount date } } } } } }";

/// Runs one job; the result (or `{error}`) goes back to the core.
pub fn run(kind: &str, arg: &str, now_ms: i64) -> Value {
    match kind {
        "git" => git(arg),
        "http" => http(arg),
        "gh" => gh(&["api", arg]),
        "gh_contrib" => gh(&["api", "graphql", "-f", &format!("query={GH_CONTRIB}")]),
        "shell" => shell(arg, now_ms),
        _ => json!({ "error": format!("unknown job {kind}") }),
    }
}

/// Output of a command, killed after `limit`: (exit code, stdout, stderr).
fn output(cmd: &mut Command, limit: Duration) -> Result<(i32, String, String), String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let (mut so, mut se) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let out = std::thread::spawn(move || {
        let mut s = String::new();
        so.by_ref().take(256 * 1024).read_to_string(&mut s).ok();
        s
    });
    let err = std::thread::spawn(move || {
        let mut s = String::new();
        se.by_ref().take(64 * 1024).read_to_string(&mut s).ok();
        s
    });
    let start = Instant::now();
    let code = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break st.code().unwrap_or(-1);
        }
        if start.elapsed() > limit {
            child.kill().ok();
            child.wait().ok();
            return Err(format!("took longer than {} s", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    Ok((
        code,
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    ))
}

/// `git status --porcelain=v2 --branch` -> branch, ahead/behind and counts.
pub fn parse_status(text: &str) -> Value {
    let (mut branch, mut ahead, mut behind) = (String::new(), 0, 0);
    let (mut changed, mut untracked, mut conflicts) = (0, 0, 0);
    for l in text.lines() {
        if let Some(b) = l.strip_prefix("# branch.head ") {
            branch = b.to_string();
        } else if let Some(ab) = l.strip_prefix("# branch.ab ") {
            let mut it = ab.split_whitespace();
            ahead = it
                .next()
                .and_then(|a| a.trim_start_matches('+').parse().ok())
                .unwrap_or(0);
            behind = it
                .next()
                .and_then(|b| b.trim_start_matches('-').parse().ok())
                .unwrap_or(0);
        } else if l.starts_with("1 ") || l.starts_with("2 ") {
            changed += 1;
        } else if l.starts_with("? ") {
            untracked += 1;
        } else if l.starts_with("u ") {
            conflicts += 1;
        }
    }
    json!({ "branch": branch, "ahead": ahead, "behind": behind, "changed": changed, "untracked": untracked, "conflicts": conflicts })
}

fn git(path: &str) -> Value {
    if !Path::new(path).is_dir() {
        return json!({ "error": "no such folder" });
    }
    let t = Duration::from_secs(10);
    let status = output(
        Command::new("git").args([
            "-C",
            path,
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
        ]),
        t,
    );
    let mut v = match status {
        Ok((0, out, _)) => parse_status(&out),
        Ok((_, _, err)) => {
            return json!({ "error": err.lines().next().unwrap_or("not a git repository") })
        }
        Err(e) => return json!({ "error": e }),
    };
    if let Ok((0, out, _)) = output(
        Command::new("git").args(["-C", path, "log", "-1", "--format=%s%x1f%ct"]),
        t,
    ) {
        let (subject, ct) = out.trim_end().split_once('\u{1f}').unwrap_or(("", "0"));
        v["subject"] = json!(subject);
        v["last_ms"] = json!(ct.parse::<i64>().unwrap_or(0) * 1000);
    }
    v["name"] = json!(Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default());
    v
}

/// One GET; ok for 2xx/3xx. Redirects are followed (at most 3).
fn http(url: &str) -> Value {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .redirects(3)
        .build();
    let start = Instant::now();
    let r = agent.get(url).call();
    let ms = start.elapsed().as_millis() as u64;
    match r {
        Ok(resp) => json!({ "ok": resp.status() < 400, "status": resp.status(), "ms": ms }),
        Err(ureq::Error::Status(code, _)) => json!({ "ok": false, "status": code, "ms": ms }),
        Err(e) => {
            json!({ "ok": false, "status": 0, "ms": ms, "error": short_error(&e.to_string()) })
        }
    }
}

fn short_error(e: &str) -> String {
    let e = e.rsplit(": ").next().unwrap_or(e);
    e.chars().take(60).collect()
}

/// `gh` with the user's own login (DockPlus never sees a token).
fn gh(args: &[&str]) -> Value {
    match output(
        Command::new("gh").args(args).env("GH_PROMPT_DISABLED", "1"),
        Duration::from_secs(20),
    ) {
        Ok((0, out, _)) => {
            serde_json::from_str(&out).unwrap_or_else(|e| json!({ "error": e.to_string() }))
        }
        Ok((_, _, err)) => {
            json!({ "error": err.lines().next().unwrap_or("gh failed").to_string() })
        }
        Err(e) if e.contains("No such file") => json!({ "error": "gh not installed" }),
        Err(e) => json!({ "error": e }),
    }
}

/// A command from the user's Commands widget, in their home folder.
fn shell(cmd: &str, now_ms: i64) -> Value {
    let home = std::env::var_os("HOME").unwrap_or_default();
    let start = Instant::now();
    let r = output(
        Command::new("sh").args(["-c", cmd]).current_dir(home),
        Duration::from_secs(120),
    );
    let ms = start.elapsed().as_millis() as u64;
    match r {
        Ok((code, out, err)) => {
            let text = if out.trim().is_empty() { err } else { out };
            let last = text
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .chars()
                .take(120)
                .collect::<String>();
            json!({ "code": code, "out": last, "ms": ms, "at_ms": now_ms + ms as i64 })
        }
        Err(e) => json!({ "code": -1, "out": e, "ms": ms, "at_ms": now_ms + ms as i64 }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_and_shell() {
        let t = "# branch.oid abc\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +2 -1\n\
                 1 .M N... 100644 100644 100644 a b src/x.rs\n2 R. N... 1 2 3 a b R100 y\tz\n? new.txt\nu UU N... 1 2 3 4 a b c f\n";
        let v = parse_status(t);
        assert_eq!(
            v,
            json!({ "branch": "main", "ahead": 2, "behind": 1, "changed": 2, "untracked": 1, "conflicts": 1 })
        );
        let r = run("shell", "echo one; echo two; exit 3", 0);
        assert_eq!(
            (r["code"].as_i64(), r["out"].as_str()),
            (Some(3), Some("two"))
        );
        assert_eq!(run("git", "/no/such/dir", 0)["error"], "no such folder");
    }

    #[test]
    fn git_on_this_repo() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let v = run("git", root, 0);
        if v.get("error").is_none() {
            assert!(
                v["branch"].is_string() && v["last_ms"].as_i64().unwrap_or(0) > 0,
                "{v}"
            );
        }
    }
}
