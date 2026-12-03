//! COSMIC clipboard source: puts an item chosen from the history back on the clipboard (ext-data-control-v1 source).
//! The source answers paste requests from any app until something else is copied.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cosmic::cctk::wayland_client::{Connection, Dispatch, QueueHandle};
use cosmic::cctk::wayland_protocols::ext::data_control::v1::client::ext_data_control_source_v1::{
    self, ExtDataControlSourceV1,
};

use crate::clip_wayland::Data;

/// What to put on the clipboard.
#[derive(Debug, Clone, PartialEq)]
pub enum Put {
    /// Plain text, and its rich text (text/html) when the copy had one.
    Text(String, Option<String>),
    Files(Vec<String>),
    Png(Vec<u8>),
}

/// Our own selection comes back as a new offer: ignore offers for this long after setting it.
const OWN_FOR: Duration = Duration::from_millis(1000);

type Offers = Arc<BTreeMap<String, Vec<u8>>>;

fn uri(path: &str) -> String {
    let mut out = String::from("file://");
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Every type the item is offered as, with its bytes.
pub fn offers(p: &Put) -> BTreeMap<String, Vec<u8>> {
    let mut m = BTreeMap::new();
    let text = |m: &mut BTreeMap<String, Vec<u8>>, t: &str| {
        for mime in [
            "text/plain;charset=utf-8",
            "text/plain",
            "UTF8_STRING",
            "STRING",
            "TEXT",
        ] {
            m.insert(mime.to_string(), t.as_bytes().to_vec());
        }
    };
    match p {
        Put::Text(t, html) => {
            text(&mut m, t);
            if let Some(h) = html {
                m.insert("text/html".into(), h.as_bytes().to_vec());
            }
        }
        Put::Files(f) => {
            let uris: Vec<String> = f.iter().map(|p| uri(p)).collect();
            m.insert("text/uri-list".into(), uris.join("\r\n").into_bytes());
            text(&mut m, &f.join("\n"));
        }
        Put::Png(b) => {
            m.insert("image/png".into(), b.clone());
        }
    }
    m
}

impl Data {
    pub fn put(&mut self, p: Put, qh: &QueueHandle<Self>) {
        let offers: Offers = Arc::new(offers(&p));
        let source = self.manager.create_data_source(qh, offers.clone());
        for mime in offers.keys() {
            source.offer(mime.clone());
        }
        self.own_until = Instant::now() + OWN_FOR;
        for (_, device) in &self.devices {
            device.set_selection(Some(&source));
        }
        if let Some(old) = self.source.replace(source) {
            old.destroy();
        }
    }
}

impl Dispatch<ExtDataControlSourceV1, Offers> for Data {
    fn event(
        state: &mut Self,
        source: &ExtDataControlSourceV1,
        event: ext_data_control_source_v1::Event,
        offers: &Offers,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_data_control_source_v1::Event::Send { mime_type, fd } => {
                // Write off the Wayland thread: a slow reader must not stall capture.
                if let Some(bytes) = offers.get(&mime_type).cloned() {
                    std::thread::spawn(move || {
                        let _ = std::fs::File::from(fd).write_all(&bytes);
                    });
                }
            }
            ext_data_control_source_v1::Event::Cancelled => {
                // Something else was copied: this source is done.
                if state.source.as_ref() == Some(source) {
                    state.source = None;
                }
                source.destroy();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offered_types() {
        let m = offers(&Put::Files(vec!["/home/a/My File.txt".into()]));
        assert_eq!(m["text/uri-list"], b"file:///home/a/My%20File.txt");
        assert_eq!(m["text/plain"], b"/home/a/My File.txt");
        assert_eq!(offers(&Put::Text("hi".into(), None))["UTF8_STRING"], b"hi");
        let rich = offers(&Put::Text("hi".into(), Some("<b>hi</b>".into())));
        assert_eq!(rich["text/html"], b"<b>hi</b>");
        assert_eq!(rich["text/plain"], b"hi");
        assert!(offers(&Put::Png(vec![1])).contains_key("image/png"));
    }
}
