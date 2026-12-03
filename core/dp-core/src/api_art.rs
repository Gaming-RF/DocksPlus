//! Now-playing art from the web (island.remote_art, off by default): https art is fetched once by the platform and cached.
//! Without the opt-in DockPlus makes no request for art; players that give file:// art always show it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::Value;

use crate::core::{Core, State};

/// Platform art fetcher: given an https URL, it later calls `Core::set_art`.
pub type ArtFetch = Arc<dyn Fn(String) + Send + Sync>;

/// Most URLs remembered (cache map and asked set) before the oldest are dropped.
const MAX_KEPT: usize = 200;

#[derive(Default)]
pub struct Art {
    /// URL -> local file the fetcher saved (None = it could not).
    pub cache: BTreeMap<String, Option<String>>,
    asked: BTreeSet<String>,
    pub fetch: Option<ArtFetch>,
}

fn remote(now: &Value) -> Option<String> {
    let url = now.get("art_url")?.as_str()?;
    (now.get("art_path").is_none_or(Value::is_null) && url.starts_with("https://"))
        .then(|| url.to_string())
}

/// Fills art_path from the cache, or asks the fetcher once per URL (only with island.remote_art on).
pub fn fill(st: &mut State, mut now: Option<Value>) -> Option<Value> {
    if !st.settings.island.remote_art {
        return now;
    }
    let Some(url) = now.as_ref().and_then(remote) else {
        return now;
    };
    match st.art.cache.get(&url) {
        Some(Some(path)) => {
            if let Some(n) = now.as_mut() {
                n["art_path"] = Value::String(path.clone());
            }
        }
        Some(None) => {}
        None => {
            if st.art.asked.len() >= MAX_KEPT {
                st.art.asked.clear();
            }
            if st.art.asked.insert(url.clone()) {
                if let Some(f) = st.art.fetch.clone() {
                    f(url);
                }
            }
        }
    }
    now
}

impl Core {
    /// Installs the platform art fetcher (see `ArtFetch`).
    pub fn set_art_fetch(&self, f: ArtFetch) {
        self.shared.state.lock().unwrap().art.fetch = Some(f);
    }

    /// The fetcher's answer for `url`: the playing track gets its art (media.changed) when it is still that track.
    pub fn set_art(&self, url: &str, path: Option<String>) {
        let media = {
            let mut st = self.shared.state.lock().unwrap();
            if st.art.cache.len() >= MAX_KEPT {
                st.art.cache.clear();
            }
            st.art.cache.insert(url.to_string(), path);
            st.media.clone()
        };
        if media.as_ref().and_then(remote).as_deref() == Some(url) {
            self.set_media(media);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    #[test]
    fn opt_in_fetches_once_and_fills() {
        let core = Core::in_memory().unwrap();
        let asked = Arc::new(Mutex::new(vec![]));
        let a = asked.clone();
        core.set_art_fetch(Arc::new(move |u| a.lock().unwrap().push(u)));
        let track = json!({"title": "t", "art_path": null, "art_url": "https://img.example/x.jpg"});
        core.set_media(Some(track.clone()));
        assert!(
            asked.lock().unwrap().is_empty(),
            "off by default: no request"
        );
        core.call("island.set_remote_art", r#"{"on":true}"#)
            .unwrap();
        core.set_media(Some(
            json!({"title": "t2", "art_path": null, "art_url": "https://img.example/x.jpg"}),
        ));
        core.set_media(Some(track.clone()));
        assert_eq!(asked.lock().unwrap().len(), 1, "one request per URL");
        core.set_art("https://img.example/x.jpg", Some("/cache/x.jpg".into()));
        let now: Value = serde_json::from_str(&core.call("media.now", "{}").unwrap()).unwrap();
        assert_eq!(now["art_path"], "/cache/x.jpg");
    }
}
