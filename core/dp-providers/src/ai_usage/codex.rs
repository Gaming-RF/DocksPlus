//! AI usage adapter: Codex CLI (~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl). token_count events carry the turn's usage.

use super::{iso_ms, Use};

/// Each `event_msg` of type `token_count` is one model reply; `last_token_usage` is that reply's tokens.
pub fn parse(text: &str) -> Vec<Use> {
    let mut model = String::new();
    let mut out = vec![];
    for (n, l) in text.lines().enumerate() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(l) else {
            continue;
        };
        let p = &v["payload"];
        if let Some(m) = p["model"].as_str() {
            model = m.to_string(); // turn_context / session_meta name the model
        }
        if v["type"] != "event_msg" || p["type"] != "token_count" {
            continue;
        }
        let last = &p["info"]["last_token_usage"];
        let k = |key: &str| last[key].as_u64().unwrap_or(0);
        let tokens =
            k("input_tokens").saturating_sub(k("cached_input_tokens")) + k("output_tokens");
        let Some(at) = v["timestamp"].as_str().and_then(iso_ms) else {
            continue;
        };
        if tokens > 0 {
            out.push(Use {
                at_ms: at,
                id: format!("{at}-{n}"),
                tokens,
                model: model.clone(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_token_counts() {
        let log = r#"{"timestamp":"2026-12-03T05:00:00Z","type":"turn_context","payload":{"model":"gpt-x"}}
{"timestamp":"2026-12-03T05:00:05Z","type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":120,"cached_input_tokens":100,"output_tokens":30}}}}
{"timestamp":"2026-12-03T05:00:06Z","type":"event_msg","payload":{"type":"token_count","info":null}}"#;
        let u = super::parse(log);
        assert_eq!(u.len(), 1);
        assert_eq!((u[0].tokens, u[0].model.as_str()), (50, "gpt-x"));
    }
}
