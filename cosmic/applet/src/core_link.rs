//! Subscription bridging dockplusd to an applet: connect (with retry), register, watch providers, then events.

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

/// What an applet needs from the core on each (re)connect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Plan {
    /// Register SURFACE as visible and fetch timers (the Timers applet).
    pub timers: bool,
    /// Providers to watch for the applet's lifetime, under `watch_surface`.
    pub watch: &'static [&'static str],
    pub watch_surface: &'static str,
}

#[derive(Debug, Clone)]
pub enum CoreMsg {
    Connected(Link, Vec<Timer>),
    Event(Box<Event>),
    Disconnected(String),
}

/// One connected session: register, list, then forward events until the daemon goes away.
async fn session(
    plan: Plan,
    out: &mut cosmic::iced::futures::channel::mpsc::Sender<CoreMsg>,
) -> Result<(), dp_client::Error> {
    let c = Client::connect().await?;
    let mut presence = Box::pin(c.presence().await?);
    let mut events = Box::pin(c.events().await?);
    let mut list = vec![];
    if plan.timers {
        c.surface_visible(SURFACE, true).await?;
        list = c.timer_list().await?;
    }
    for p in plan.watch {
        c.provider_watch(p, plan.watch_surface, true).await?;
    }
    let _ = out.send(CoreMsg::Connected(Link(c), list)).await;
    loop {
        tokio::select! {
            Some(ev) = events.next() => { let _ = out.send(CoreMsg::Event(Box::new(ev))).await; }
            Some(up) = presence.next() => if up {
                return Ok(()); // daemon restarted: reconnect to re-register and re-list
            } else {
                return Err(dp_client::Error::Core("core stopped".into()));
            },
            else => return Ok(()),
        }
    }
}

pub fn subscription(plan: Plan) -> Subscription<CoreMsg> {
    Subscription::run_with(plan, |plan| {
        let plan = *plan;
        stream::channel(32, async move |mut out| loop {
            if let Err(e) = session(plan, &mut out).await {
                let _ = out.send(CoreMsg::Disconnected(e.to_string())).await;
                // Missing or stopped daemon: retry gently (D-Bus activation starts it when installed).
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        })
    })
}
