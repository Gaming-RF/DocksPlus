//! AI usage adapter: Claude Code (~/.claude/projects/<project>/<session>.jsonl, one JSON record per line).

use super::{iso_ms, Use};

/// Assistant records carry message.id, message.model and message.usage; cache reads are not counted as new tokens.
pub fn parse(text: &str) -> Vec<Use> {
    text.lines()
        .filter(|l| l.contains("\"assistant\"") && l.contains("\"usage\""))
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v["type"] == "assistant")
        .filter_map(|v| {
            let m = &v["message"];
            let u = &m["usage"];
            let n = |k: &str| u[k].as_u64().unwrap_or(0);
            Some(Use {
                at_ms: iso_ms(v["timestamp"].as_str()?)?,
                id: m["id"].as_str().or(v["requestId"].as_str())?.to_string(),
                tokens: n("input_tokens") + n("output_tokens") + n("cache_creation_input_tokens"),
                model: m["model"].as_str().unwrap_or_default().to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_assistant_usage() {
        let log = r#"{"type":"user","timestamp":"2026-12-03T05:50:00Z","message":{"role":"user"}}
{"type":"assistant","timestamp":"2026-12-03T05:51:41.554Z","message":{"id":"msg_1","model":"claude-x","usage":{"input_tokens":2,"cache_creation_input_tokens":70,"cache_read_input_tokens":9999,"output_tokens":28}}}
not json"#;
        let u = super::parse(log);
        assert_eq!(u.len(), 1);
        assert_eq!(
            (u[0].id.as_str(), u[0].tokens, u[0].model.as_str()),
            ("msg_1", 100, "claude-x")
        );
    }
}
