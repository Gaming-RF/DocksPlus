//! dp-client: async D-Bus client for dockplusd: typed API (gen/api.rs), event stream, timer helpers.

#[rustfmt::skip] // generated; `just lint` compares it byte-for-byte with dp-codegen output
#[path = "gen/api.rs"]
mod api;
pub mod timer_format;

pub use api::*;

use futures_util::{Stream, StreamExt};
use serde::de::DeserializeOwned;

/// In its own module: the proxy macro generates a signal type named `Event` that would shadow ours.
mod bus {
    #[zbus::proxy(
        interface = "org.dockplus.Core1",
        default_service = "org.dockplus.Core1",
        default_path = "/org/dockplus/Core1"
    )]
    pub trait Core1 {
        fn call(&self, method: &str, args: &str) -> zbus::Result<String>;
        #[zbus(signal)]
        fn event(&self, topic: String, payload: String) -> zbus::Result<()>;
    }
}
use bus::Core1Proxy;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("D-Bus: {0}")]
    Dbus(#[from] zbus::Error),
    /// The core refused the call; message is "Code: message".
    #[error("{0}")]
    Core(String),
    #[error("bad reply: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Clone)]
pub struct Client {
    proxy: Core1Proxy<'static>,
}

impl Client {
    /// Connects to the session bus. The daemon is D-Bus activated on the first call.
    pub async fn connect() -> Result<Self, Error> {
        let conn = zbus::Connection::session().await?;
        Ok(Client {
            proxy: Core1Proxy::new(&conn).await?,
        })
    }

    pub(crate) async fn call_typed<T: DeserializeOwned>(
        &self,
        method: &str,
        args: serde_json::Value,
    ) -> Result<T, Error> {
        let out = self
            .proxy
            .call(method, &args.to_string())
            .await
            .map_err(|e| match e {
                zbus::Error::MethodError(_, Some(msg), _) => Error::Core(msg),
                e => Error::Dbus(e),
            })?;
        Ok(serde_json::from_str(&out)?)
    }

    /// Every core event, decoded. Unknown topics are skipped.
    pub async fn events(&self) -> Result<impl Stream<Item = Event> + use<>, Error> {
        let signals = self.proxy.receive_event().await?;
        Ok(signals.filter_map(|sig| async move {
            let a = sig.args().ok()?;
            Event::decode(&a.topic, &a.payload)
        }))
    }

    /// Yields `true` when dockplusd (re)appears and `false` when it goes away; re-fetch state on `true`.
    pub async fn presence(&self) -> Result<impl Stream<Item = bool> + use<>, Error> {
        let changes = self.proxy.inner().receive_owner_changed().await?;
        Ok(changes.map(|owner| owner.is_some()))
    }
}
