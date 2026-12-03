//! Now-playing web art (only with island.remote_art on): downloads an https image once into the cache and tells the core.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use dp_core::Core;
use tokio::sync::mpsc::UnboundedReceiver;

const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Cached images kept (oldest go first).
const KEEP: usize = 64;

fn dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("dockplus").join("art")
}

fn name(url: &str) -> String {
    let mut h = DefaultHasher::new();
    url.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn prune(dir: &PathBuf) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= KEEP {
        return;
    }
    files.sort();
    for (_, p) in &files[..files.len() - KEEP] {
        let _ = std::fs::remove_file(p);
    }
}

/// The image's local path (cached), or why not.
fn fetch(url: &str) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("not https".into());
    }
    let dir = dir();
    let stem = name(url);
    for ext in ["jpg", "png", "webp"] {
        let p = dir.join(format!("{stem}.{ext}"));
        if p.exists() {
            return Ok(p.to_string_lossy().into_owned());
        }
    }
    let r = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .redirects(3)
        .build()
        .get(url)
        .call()
        .map_err(|e| e.to_string())?;
    let ext = match r.content_type() {
        "image/png" => "png",
        "image/webp" => "webp",
        "image/jpeg" | "image/jpg" => "jpg",
        other => return Err(format!("not an image ({other})")),
    };
    let mut bytes = vec![];
    r.into_reader()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("image too large".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let p = dir.join(format!("{stem}.{ext}"));
    std::fs::write(&p, &bytes).map_err(|e| e.to_string())?;
    prune(&dir);
    Ok(p.to_string_lossy().into_owned())
}

/// Answers each art request, one at a time.
pub async fn run(core: Arc<Core>, mut asks: UnboundedReceiver<String>) {
    while let Some(url) = asks.recv().await {
        let u = url.clone();
        match tokio::task::spawn_blocking(move || fetch(&u)).await {
            Ok(Ok(path)) => core.set_art(&url, Some(path)),
            Ok(Err(e)) => {
                eprintln!("dockplusd: art: {e}");
                core.set_art(&url, None);
            }
            Err(e) => eprintln!("dockplusd: art task: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_refusals() {
        assert_eq!(name("https://a/x.jpg"), name("https://a/x.jpg"));
        assert_ne!(name("https://a/x.jpg"), name("https://a/y.jpg"));
        assert!(fetch("http://plain.example/x.jpg").is_err());
    }
}
