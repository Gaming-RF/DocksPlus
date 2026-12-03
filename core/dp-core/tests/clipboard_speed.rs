//! Phase 2 gate, measured: clipboard.list searching 10,000 stored items (run: cargo test --release -- --ignored speed).

use std::time::Instant;

use dp_core::settings::Settings;
use dp_core::Core;
use serde_json::json;

#[test]
#[ignore = "timing; run in release"]
fn search_10k_items_speed() {
    let mut s = Settings::default();
    s.modules.insert("clipboard".into(), true);
    s.clipboard.max_items = 0; // keep all 10,000
    let c = Core::in_memory_with(s).unwrap();
    for i in 0..10_000 {
        let text = format!(
            "Item {i} lorem ipsum dolor sit amet consectetur adipiscing elit {}",
            "word ".repeat(20)
        );
        let a = json!({ "text": text, "files": [], "image_png_b64": null, "types": ["text/plain"], "source_app": "bench" });
        c.call("clipboard.add", &a.to_string()).unwrap();
    }
    let all = c
        .call(
            "clipboard.list",
            &json!({ "query": "", "filter": "", "limit": 100_000 }).to_string(),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<serde_json::Value>>(&all)
            .unwrap()
            .len(),
        10_000
    );
    let mut worst = 0;
    for q in ["adipscing elitt", "Item 9999", "zzz nothing", ""] {
        let t = Instant::now();
        c.call(
            "clipboard.list",
            &json!({ "query": q, "filter": "", "limit": 0 }).to_string(),
        )
        .unwrap();
        let ms = t.elapsed().as_millis();
        println!("clipboard.list {q:?}: {ms} ms");
        worst = worst.max(ms);
    }
    assert!(worst < 30, "slowest search {worst} ms (budget 30 ms)");
}
