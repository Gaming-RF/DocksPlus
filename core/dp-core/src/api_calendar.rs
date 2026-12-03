//! API: calendar.* — upcoming events reported by a shell (GNOME's calendar server); Up Next and the meeting activity.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{ok, parse, to_json, Outcome};
use crate::core::State;
use crate::error::Error;

/// A meeting becomes a live activity this long before it starts.
pub const SOON_MS: i64 = 10 * 60_000;
const MAX_EVENTS: usize = 200;

/// Matches `type.CalEvent` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalEvent {
    pub id: String,
    pub title: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub all_day: bool,
    pub url: Option<String>,
}

#[derive(Deserialize)]
struct Events {
    events: Vec<CalEvent>,
}
#[derive(Deserialize)]
struct Limit {
    limit: u32,
}

/// Not ended yet, soonest first.
pub fn upcoming(events: &[CalEvent], now: i64) -> Vec<CalEvent> {
    let mut out: Vec<CalEvent> = events.iter().filter(|e| e.end_ms > now).cloned().collect();
    out.sort_by_key(|e| (e.start_ms, e.end_ms));
    out
}

/// The timed event that starts within SOON_MS or is under way (not all-day ones).
pub fn meeting(events: &[CalEvent], now: i64) -> Option<&CalEvent> {
    events
        .iter()
        .filter(|e| !e.all_day && e.end_ms > now && e.start_ms - SOON_MS <= now)
        .min_by_key(|e| e.start_ms)
}

/// Next moment the meeting activity can change (an event coming within SOON_MS, or one ending).
pub fn next_change(events: &[CalEvent], now: i64) -> Option<i64> {
    events
        .iter()
        .filter(|e| !e.all_day)
        .flat_map(|e| [e.start_ms - SOON_MS, e.start_ms, e.end_ms])
        .filter(|t| *t > now)
        .min()
}

/// First http(s) link in the text that looks like a meeting (Join button).
pub fn meeting_link(text: &str) -> Option<String> {
    const HOSTS: &[&str] = &[
        "meet.google.com",
        "zoom.us",
        "teams.microsoft.com",
        "teams.live.com",
        "meet.jit.si",
        "webex.com",
        "whereby.com",
        "gotomeeting.com",
    ];
    text.split(|c: char| c.is_whitespace() || "<>\"()[]".contains(c))
        .map(|w| w.trim_end_matches([')', '.', ',', ';']))
        .find(|w| {
            (w.starts_with("https://") || w.starts_with("http://"))
                && HOSTS.iter().any(|h| w.contains(h))
        })
        .map(str::to_string)
}

pub(crate) fn dispatch(
    st: &mut State,
    method: &str,
    args: Value,
    now: i64,
) -> Result<Outcome, Error> {
    match method {
        "calendar.upcoming" => {
            let a: Limit = parse(args)?;
            let mut list = upcoming(&st.calendar, now);
            list.truncate(a.limit.max(1) as usize);
            Ok(Outcome::reply(to_json(&list)))
        }
        "calendar.set_events" => {
            let a: Events = parse(args)?;
            let mut list: Vec<CalEvent> = a
                .events
                .into_iter()
                .filter(|e| e.end_ms >= e.start_ms)
                .map(|mut e| {
                    if e.url.is_none() {
                        e.url = meeting_link(&e.title);
                    }
                    e
                })
                .collect();
            list = upcoming(&list, now);
            list.truncate(MAX_EVENTS);
            if list == st.calendar {
                return Ok(Outcome::reply(ok()));
            }
            st.calendar = list;
            let v = to_json(&st.calendar);
            Ok(
                Outcome::with(ok(), vec![("calendar.changed", json!({ "events": v }))])
                    .rescheduling(),
            )
        }
        _ => Err(Error::UnknownMethod(method.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, start: i64, end: i64, all_day: bool) -> CalEvent {
        CalEvent {
            id: id.into(),
            title: id.into(),
            start_ms: start,
            end_ms: end,
            all_day,
            url: None,
        }
    }

    #[test]
    fn meeting_window_and_next_change() {
        let m = 60_000;
        let list = [
            ev("later", 60 * m, 90 * m, false),
            ev("holiday", 0, 1440 * m, true),
        ];
        assert!(
            meeting(&list, 0).is_none(),
            "all-day and far-off events are not live"
        );
        assert_eq!(next_change(&list, 0), Some(50 * m));
        assert_eq!(meeting(&list, 50 * m).unwrap().id, "later");
        assert_eq!(
            meeting(&list, 89 * m).unwrap().id,
            "later",
            "live while under way"
        );
        assert!(meeting(&list, 90 * m).is_none());
        assert_eq!(next_change(&list, 50 * m), Some(60 * m));
    }

    #[test]
    fn links_and_ordering() {
        let t = "Standup (https://meet.google.com/abc-defg-hij).";
        assert_eq!(
            meeting_link(t).as_deref(),
            Some("https://meet.google.com/abc-defg-hij")
        );
        assert_eq!(meeting_link("see https://example.com/x"), None);
        let list = [
            ev("b", 20, 30, false),
            ev("a", 10, 40, false),
            ev("gone", 0, 5, false),
        ];
        let ids: Vec<_> = upcoming(&list, 6).into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["a", "b"]);
    }
}
