//! AI usage provider: tokens and messages today and in the last 5 hours per AI coding tool, read from its local logs.
//! Read-only, no network. Adapters (catalog ai_adapter) live in ai_usage/<id>.rs; tools that are not installed are left out.

#[path = "ai_usage/claude_code.rs"]
pub mod claude_code;
#[path = "ai_usage/codex.rs"]
pub mod codex;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::Provider;

/// Claude's usage limits count a rolling five-hour window; the others are shown on the same clock.
pub const WINDOW_MS: i64 = 5 * 3_600_000;
const DAY_MS: i64 = 86_400_000;

/// One model reply: when, which message (logs repeat a reply once per content block), its tokens.
#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    pub at_ms: i64,
    pub id: String,
    pub tokens: u64,
    pub model: String,
}

/// Matches `type.AiTool` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AiTool {
    pub id: String,
    pub name: String,
    pub today_tokens: u64,
    pub today_messages: u32,
    pub window_tokens: u64,
    pub last_used_ms: Option<i64>,
    pub model: String,
}

/// Totals for one tool from its uses (deduplicated by id, last record wins).
pub fn summarise(id: &str, name: &str, uses: &[Use], now: i64, day_start: i64) -> AiTool {
    let mut by_id: HashMap<&str, &Use> = HashMap::new();
    for u in uses {
        by_id.insert(&u.id, u);
    }
    let mut t = AiTool {
        id: id.into(),
        name: name.into(),
        today_tokens: 0,
        today_messages: 0,
        window_tokens: 0,
        last_used_ms: None,
        model: String::new(),
    };
    let mut last = i64::MIN;
    for u in by_id.values() {
        if u.at_ms >= day_start {
            t.today_tokens += u.tokens;
            t.today_messages += 1;
        }
        if u.at_ms > now - WINDOW_MS {
            t.window_tokens += u.tokens;
        }
        if u.at_ms > last {
            last = u.at_ms;
            t.model = u.model.clone();
        }
    }
    t.last_used_ms = (last != i64::MIN).then_some(last);
    t
}

/// "2026-12-03T05:51:41.554Z" (or with +hh:mm) -> ms since the epoch.
pub fn iso_ms(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (
        n(0, 4)?,
        n(5, 7)?,
        n(8, 10)?,
        n(11, 13)?,
        n(14, 16)?,
        n(17, 19)?,
    );
    let rest = &s[19..];
    let (frac, zone) = match rest.strip_prefix('.') {
        Some(r) => {
            let end = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
            let digits = &r[..end.min(3)];
            let ms = format!("{digits:0<3}").parse::<i64>().ok()?;
            (ms, &r[end..])
        }
        None => (0, rest),
    };
    let offset_min = match zone {
        "" | "Z" => 0,
        z => {
            let sign = if z.starts_with('-') { -1 } else { 1 };
            let hh: i64 = z.get(1..3)?.parse().ok()?;
            let mm: i64 = z.get(4..6).and_then(|m| m.parse().ok()).unwrap_or(0);
            sign * (hh * 60 + mm)
        }
    };
    // Days from civil (Howard Hinnant).
    let (y2, m2) = if mo <= 2 {
        (y - 1, mo + 9)
    } else {
        (y, mo - 3)
    };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + mi - offset_min) * 60_000 + se * 1000 + frac)
}

/// Local midnight today, in ms (libc localtime for the offset).
fn local_day_start(now_ms: i64) -> i64 {
    let t = (now_ms / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return now_ms - now_ms.rem_euclid(DAY_MS);
    }
    let since_midnight =
        (tm.tm_hour as i64 * 3600 + tm.tm_min as i64 * 60 + tm.tm_sec as i64) * 1000;
    now_ms - since_midnight - now_ms.rem_euclid(1000)
}

/// .jsonl files under `root` (any depth up to 4) changed in the last day.
pub fn recent_logs(root: &Path, now: SystemTime) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u32, now: SystemTime, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() && depth > 0 {
                walk(&p, depth - 1, now, out);
            } else if p.extension().is_some_and(|x| x == "jsonl") {
                let fresh = meta
                    .modified()
                    .ok()
                    .and_then(|m| now.duration_since(m).ok());
                if fresh.is_some_and(|age| age < Duration::from_secs(86_400)) {
                    out.push(p);
                }
            }
        }
    }
    let mut out = vec![];
    walk(root, 4, now, &mut out);
    out
}

/// Parsed uses per log file, re-read only when the file grew (logs are append-only).
#[derive(Default)]
pub struct LogCache {
    files: HashMap<PathBuf, (u64, Vec<Use>)>,
}

impl LogCache {
    pub fn uses(&mut self, files: &[PathBuf], parse: fn(&str) -> Vec<Use>) -> Vec<Use> {
        self.files.retain(|p, _| files.contains(p));
        let mut out = vec![];
        for f in files {
            let len = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
            let fresh = self.files.get(f).is_none_or(|(l, _)| *l != len);
            if fresh {
                let text = std::fs::read_to_string(f).unwrap_or_default();
                self.files.insert(f.clone(), (len, parse(&text)));
            }
            out.extend(self.files[f].1.iter().cloned());
        }
        out
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

#[derive(Default)]
pub struct AiUsage {
    claude: LogCache,
    codex: LogCache,
}

impl Provider for AiUsage {
    fn id(&self) -> &'static str {
        "ai_usage"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let now = SystemTime::now();
        let now_ms = now.duration_since(UNIX_EPOCH).ok()?.as_millis() as i64;
        let day = local_day_start(now_ms);
        let mut tools = vec![];
        let claude_root = std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".claude"))
            .join("projects");
        if claude_root.is_dir() {
            let uses = self
                .claude
                .uses(&recent_logs(&claude_root, now), claude_code::parse);
            tools.push(summarise("claude_code", "Claude Code", &uses, now_ms, day));
        }
        let codex_root = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".codex"))
            .join("sessions");
        if codex_root.is_dir() {
            let uses = self
                .codex
                .uses(&recent_logs(&codex_root, now), codex::parse);
            tools.push(summarise("codex", "Codex", &uses, now_ms, day));
        }
        Some(serde_json::json!({ "tools": tools }))
    }

    fn reset(&mut self) {
        *self = AiUsage::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_times() {
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2026-12-03T05:51:41.554Z"), Some(1_796_277_101_554));
        assert_eq!(
            iso_ms("2026-12-03T07:51:41.554+02:00"),
            Some(1_796_277_101_554)
        );
        assert_eq!(iso_ms("garbage"), None);
    }

    #[test]
    fn totals_dedupe_and_windows() {
        let u = |at: i64, id: &str, tokens: u64| Use {
            at_ms: at,
            id: id.into(),
            tokens,
            model: id.into(),
        };
        let h = 3_600_000;
        let uses = [
            u(h, "a", 10),
            u(h, "a", 12),
            u(7 * h, "b", 5),
            u(-h, "old", 100),
        ];
        let t = summarise("x", "X", &uses, 8 * h, 0);
        assert_eq!(
            (t.today_tokens, t.today_messages, t.window_tokens),
            (17, 2, 5)
        );
        assert_eq!((t.last_used_ms, t.model.as_str()), (Some(7 * h), "b"));
    }
}
