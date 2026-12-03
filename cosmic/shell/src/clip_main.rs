//! `dockplus-cosmic-shell clipboard`: copies clip_capture reads go to the core (clipboard.add); an item the core moves
//! to the top that isn't the copy just made (clipboard.use from a history list) is put back on the clipboard.

use std::sync::mpsc;

use base64::Engine;
use dp_client::{ClipItem, Event};
use futures_util::StreamExt;

use crate::clip_capture::Copy;
use crate::clip_source::Put;
use crate::clip_wayland;

/// What the item puts on the clipboard; None when there is nothing to put (or the image file is gone).
fn put_for(i: &ClipItem) -> Option<Put> {
    match i.kind.as_str() {
        "image" => std::fs::read(i.blob.as_ref()?).ok().map(Put::Png),
        "file" if !i.files.is_empty() => Some(Put::Files(i.files.clone())),
        _ if !i.text.is_empty() => Some(Put::Text(i.text.clone(), i.html.clone())),
        _ => None,
    }
}

/// True when `i` is the copy we just made (then the clipboard already holds it).
fn same(i: &ClipItem, last: &Option<Copy>) -> bool {
    let Some(c) = last else { return false };
    match i.kind.as_str() {
        "file" => i.files == c.files,
        "image" => c.png.is_some(),
        _ => c.text.as_deref() == Some(i.text.as_str()),
    }
}

pub fn run() -> cosmic::iced::Result {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    rt.block_on(async {
        let (tx, mut copies) = tokio::sync::mpsc::unbounded_channel();
        let (put_tx, put_rx) = mpsc::channel();
        std::thread::spawn(move || {
            if let Err(e) = clip_wayland::run(tx, put_rx) {
                eprintln!("dockplus clipboard: {e}");
                std::process::exit(1);
            }
        });
        let mut last: Option<Copy> = None;
        loop {
            let Ok(cl) = dp_client::Client::connect().await else {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                continue;
            };
            let Ok(events) = cl.events().await else {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                continue;
            };
            let mut events = Box::pin(events);
            loop {
                tokio::select! {
                    c = copies.recv() => {
                        let Some(c) = c else { return };
                        let png = c.png.as_ref().map(|b| base64::engine::general_purpose::STANDARD.encode(b));
                        let r = cl.clipboard_add(c.text.clone(), c.files.clone(), png, c.html.clone(), c.types.clone(), &c.source_app).await;
                        last = Some(c);
                        if let Err(e) = r {
                            eprintln!("dockplus clipboard: {e}");
                            break; // reconnect
                        }
                    }
                    ev = events.next() => match ev {
                        Some(Event::ClipboardAdded(i)) if !same(&i, &last) => {
                            if let Some(p) = put_for(&i) {
                                last = None;
                                let _ = put_tx.send(p);
                            }
                        }
                        Some(_) => {}
                        None => break, // the daemon went away: reconnect
                    },
                }
            }
        }
    });
    Ok(())
}
