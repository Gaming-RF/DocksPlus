//! COSMIC clipboard capture: each new selection (ext-data-control-v1) is read (text + HTML, files, PNG) and handed on.
//! Password managers (by the focused app, from zcosmic_toplevel_info) and secret-marked copies are never read.

use std::collections::BTreeSet;
use std::io::Read;
use std::os::fd::AsFd;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use cosmic::cctk::wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};
use cosmic::cctk::wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self, ExtDataControlDeviceV1},
    ext_data_control_offer_v1::{self, ExtDataControlOfferV1},
};

use crate::clip_wayland::Data;

/// One copy, read: what the core's clipboard.add takes.
#[derive(Debug, Clone, Default)]
pub struct Copy {
    pub text: Option<String>,
    pub files: Vec<String>,
    pub png: Option<Vec<u8>>,
    pub html: Option<String>,
    pub types: Vec<String>,
    pub source_app: String,
}

const TEXT_TYPES: &[&str] = &[
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(serde::Deserialize)]
struct Lists {
    password_managers: Vec<String>,
    concealed_types: Vec<String>,
}

fn lists() -> Lists {
    toml::from_str(include_str!("../../../catalog/clipboard.toml")).expect("catalog/clipboard.toml")
}

/// Never read: a password manager's copy, or one marked secret / transient.
pub fn never_read(app: &str, types: &[String]) -> bool {
    let l = lists();
    let app = app.to_lowercase();
    l.password_managers
        .iter()
        .any(|p| !app.is_empty() && app.contains(p.as_str()))
        || types
            .iter()
            .any(|t| l.concealed_types.iter().any(|c| c.eq_ignore_ascii_case(t)))
}

impl Data {
    /// Reads one mime type of an offer through a pipe (the source app writes, we read; capped and timed out).
    fn receive(&self, offer: &ExtDataControlOfferV1, mime: &str) -> Option<Vec<u8>> {
        let (mut r, w) = std::io::pipe().ok()?;
        offer.receive(mime.to_string(), w.as_fd());
        drop(w);
        self.conn.flush().ok()?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = vec![];
            let ok = (&mut r).take(MAX_BYTES + 1).read_to_end(&mut buf).is_ok();
            let _ = tx.send(ok.then_some(buf));
        });
        rx.recv_timeout(READ_TIMEOUT)
            .ok()
            .flatten()
            .filter(|b| b.len() as u64 <= MAX_BYTES)
    }

    fn selection(&mut self, offer: ExtDataControlOfferV1) {
        let types: Vec<String> = offer
            .data::<Mutex<BTreeSet<String>>>()
            .map(|m| m.lock().unwrap().iter().cloned().collect())
            .unwrap_or_default();
        // Our own selection (an item chosen from the history) is not a new copy.
        if Instant::now() < self.own_until {
            offer.destroy();
            return;
        }
        let app = self.focused_app();
        if std::env::var_os("DOCKPLUS_CLIP_TRACE").is_some() {
            eprintln!("dockplus clipboard: selection from {app:?}: {types:?}");
        }
        if types.is_empty() || never_read(&app, &types) {
            offer.destroy();
            return;
        }
        let has = |t: &str| types.iter().any(|x| x == t);
        let mut c = Copy {
            types: types.clone(),
            source_app: app,
            ..Default::default()
        };
        if has("text/uri-list") {
            if let Some(b) = self.receive(&offer, "text/uri-list") {
                c.files = String::from_utf8_lossy(&b)
                    .lines()
                    .filter_map(|u| u.strip_prefix("file://"))
                    .map(|p| percent_decode(p.trim()))
                    .filter(|p| !p.is_empty())
                    .collect();
            }
        }
        if c.files.is_empty() && has("image/png") {
            c.png = self.receive(&offer, "image/png");
        }
        if c.png.is_none() {
            if let Some(t) = TEXT_TYPES.iter().find(|t| has(t)) {
                c.text = self
                    .receive(&offer, t)
                    .map(|b| String::from_utf8_lossy(&b).into_owned());
            }
            // Rich text rides along with the plain text (the core keeps it for copying again).
            if c.text.is_some() && has("text/html") {
                c.html = self
                    .receive(&offer, "text/html")
                    .map(|b| String::from_utf8_lossy(&b).into_owned());
            }
        }
        offer.destroy();
        if c.text.is_some() || !c.files.is_empty() || c.png.is_some() {
            let _ = self.tx.send(c);
        }
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Dispatch<ExtDataControlDeviceV1, ()> for Data {
    fn event(
        state: &mut Self,
        _: &ExtDataControlDeviceV1,
        event: ext_data_control_device_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_data_control_device_v1::Event::Selection { id: Some(offer) } => {
                state.selection(offer)
            }
            ext_data_control_device_v1::Event::PrimarySelection { id: Some(offer) } => {
                offer.destroy()
            }
            _ => {}
        }
    }

    event_created_child!(Data, ExtDataControlDeviceV1, [
        ext_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ExtDataControlOfferV1, Mutex::new(BTreeSet::new())),
    ]);
}

impl Dispatch<ExtDataControlOfferV1, Mutex<BTreeSet<String>>> for Data {
    fn event(
        _: &mut Self,
        _: &ExtDataControlOfferV1,
        event: ext_data_control_offer_v1::Event,
        types: &Mutex<BTreeSet<String>>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_data_control_offer_v1::Event::Offer { mime_type } = event {
            types.lock().unwrap().insert(mime_type);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_and_paths() {
        assert!(never_read("org.keepassxc.KeePassXC", &[]));
        assert!(never_read("firefox", &["x-kde-passwordManagerHint".into()]));
        assert!(!never_read("firefox", &["text/plain".into()]));
        assert!(!never_read("", &["text/plain".into()]));
        assert_eq!(
            percent_decode("/home/a/My%20File.txt"),
            "/home/a/My File.txt"
        );
        assert_eq!(percent_decode("/x/100%"), "/x/100%");
    }
}
