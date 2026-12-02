//! Subscription bridging dockplusd to the applet: connect (with retry), initial list, then events.

use std::time::Duration;

use cosmic::iced::futures::SinkExt;
use cosmic::iced::{stream, Subscription};
use dp_client::{Client, Event, Timer};
use futures_util::StreamExt;

/// Surface id this applet reports for ring ownership.
pub const SURFACE: &str = "cosmic-panel";

/// Client wrapper so messages can derive Debug.
#[derive(Clone)]
pub struct Link(pub Client);

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Link")
    }
}

#[derive(Debug, Clone)]
pub enum CoreMsg {
    Connected(Link, Vec<Timer>),
    Event(Event),
    Disconnected(String),
}

/// One connected session: register, list, then forward events until the daemon goes away.
async fn session(
    out: &mut cosmic::iced::futures::channel::mpsc::Sender<CoreMsg>,
) -> Result<(), dp_client::Error> {
    let c = Client::connect().await?;
    let mut presence = Box::pin(c.presence().await?);
    let mut events = Box::pin(c.events().await?);
    c.surface_visible(SURFACE, true).await?;
    let list = c.timer_list().await?;
    let _ = out.send(CoreMsg::Connected(Link(c), list)).await;
    loop {
        tokio::select! {
            Some(ev) = events.next() => { let _ = out.send(CoreMsg::Event(ev)).await; }
            Some(up) = presence.next() => if up {
                return Ok(()); // daemon restarted: reconnect to re-register and re-list
            } else {
                return Err(dp_client::Error::Core("core stopped".into()));
            },
            else => return Ok(()),
        }
    }
}

pub fn subscription() -> Subscription<CoreMsg> {
    Subscription::run(|| {
        stream::channel(32, async |mut out| loop {
            if let Err(e) = session(&mut out).await {
                let _ = out.send(CoreMsg::Disconnected(e.to_string())).await;
                // Missing or stopped daemon: retry gently (D-Bus activation starts it when installed).
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        })
    })
}
