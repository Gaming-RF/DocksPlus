//! Contract: dispatch handles exactly the methods in api/dockplus.api.toml; catalog counts match the plan.

use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(rel: &str) -> toml::Value {
    toml::from_str(&std::fs::read_to_string(root().join(rel)).unwrap()).unwrap()
}

#[test]
fn dispatch_matches_api_file() {
    let api = load("api/dockplus.api.toml");
    let mut want = BTreeSet::new();
    for section in ["command", "query"] {
        want.extend(api[section].as_table().unwrap().keys().cloned());
    }
    let have: BTreeSet<String> = dp_core::METHODS.iter().map(|s| s.to_string()).collect();
    assert_eq!(have, want);
    assert_eq!(
        api["version"].as_integer().unwrap() as u32,
        dp_core::API_VERSION
    );
}

fn count(rel: &str, key: &str, f: impl Fn(&toml::Value) -> bool) -> usize {
    load(rel)[key]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| f(v))
        .count()
}

fn has_surface(v: &toml::Value, s: &str) -> bool {
    v["surfaces"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x.as_str() == Some(s))
}

#[test]
fn catalog_counts_match_plan() {
    assert_eq!(
        count("catalog/widgets.toml", "widget", |v| has_surface(v, "dock")),
        47
    );
    assert_eq!(
        count("catalog/widgets.toml", "widget", |v| has_surface(v, "desk")),
        56
    );
    assert_eq!(count("catalog/menubar.toml", "item", |_| true), 33);
    assert_eq!(count("catalog/island-tabs.toml", "tab", |_| true), 17);
    assert_eq!(count("catalog/tiles-actions.toml", "action", |_| true), 42);
    assert_eq!(count("catalog/modules.toml", "module", |_| true), 8);
}

#[test]
fn catalog_ids_unique() {
    for (rel, key) in [
        ("catalog/widgets.toml", "widget"),
        ("catalog/menubar.toml", "item"),
        ("catalog/island-tabs.toml", "tab"),
        ("catalog/tiles-actions.toml", "action"),
    ] {
        let ids: Vec<_> = load(rel)[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["id"].as_str().unwrap().to_string())
            .collect();
        let set: BTreeSet<_> = ids.iter().collect();
        assert_eq!(set.len(), ids.len(), "duplicate id in {rel}");
    }
}

fn type_fields(api: &toml::Value, name: &str) -> BTreeSet<String> {
    api["type"][name]
        .as_table()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

/// Each provider's sample has exactly the fields of `type.<Id>Sample`, and every provider event is declared.
#[cfg(target_os = "linux")]
#[test]
fn provider_samples_match_api_types() {
    let api = load("api/dockplus.api.toml");
    for id in dp_providers::IMPLEMENTED {
        let mut p = dp_providers::build(id).unwrap();
        let mut v = p.sample();
        if v.is_none() {
            std::thread::sleep(std::time::Duration::from_millis(300));
            v = p.sample();
        }
        let v = v.unwrap_or_else(|| panic!("{id} gave no sample"));
        let keys: BTreeSet<String> = v.as_object().unwrap().keys().cloned().collect();
        let pascal: String = id
            .split('_')
            .map(|w| w[..1].to_uppercase() + &w[1..])
            .collect();
        assert_eq!(keys, type_fields(&api, &format!("{pascal}Sample")), "{id}");
        let ev = &api["event"][format!("provider.{id}").as_str()];
        assert_eq!(
            ev["payload"].as_str(),
            Some(format!("{pascal}Sample").as_str())
        );
    }
}

#[test]
fn clip_item_matches_api_type() {
    let mut s = dp_core::settings::Settings::default();
    s.modules.insert("clipboard".into(), true);
    let c = dp_core::Core::in_memory_with(s).unwrap();
    let args = r#"{"text":"hi","files":[],"image_png_b64":null,"types":[],"source_app":"x"}"#;
    let v: serde_json::Value =
        serde_json::from_str(&c.call("clipboard.add", args).unwrap()).unwrap();
    let keys: BTreeSet<String> = v.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        type_fields(&load("api/dockplus.api.toml"), "ClipItem")
    );
}
