//! Core bridge: one tokio runtime + dp-client connection; runs calls off the GTK thread and hands results back to it.

use std::cell::Cell;
use std::future::Future;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use adw::prelude::*;
use dp_client::{Client, Error, Event};
use futures_util::StreamExt;
use gtk::glib;
use tokio::sync::OnceCell;

fn rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

/// The daemon is D-Bus activated, so the first call also starts it.
async fn client() -> Result<Client, Error> {
    static C: OnceCell<Client> = OnceCell::const_new();
    C.get_or_try_init(Client::connect).await.cloned()
}

/// What every page needs: the window (for dialogs) and a place for error toasts.
#[derive(Clone)]
pub struct Ctx {
    pub window: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    /// Until then, core events are echoes of our own writes: reloading on them would undo newer clicks.
    pub quiet_until: Rc<Cell<Option<Instant>>>,
}

/// How long after a write its echo events are ignored.
const ECHO: Duration = Duration::from_millis(800);

impl Ctx {
    pub fn toast(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::new(text));
    }

    /// Runs `f` with the client on the runtime; `ok` gets the reply on the GTK thread, errors become a toast.
    pub fn call<T, F, Fut>(&self, f: F, ok: impl FnOnce(T) + 'static)
    where
        T: Send + 'static,
        F: FnOnce(Client) -> Fut + Send + 'static,
        Fut: Future<Output = Result<T, Error>> + Send + 'static,
    {
        let h = rt().spawn(async move { f(client().await?).await });
        let ctx = self.clone();
        glib::spawn_future_local(async move {
            match h.await {
                Ok(Ok(v)) => ok(v),
                Ok(Err(e)) => ctx.toast(&format!("DockPlus core: {e}")),
                Err(e) => ctx.toast(&format!("DockPlus core: {e}")),
            }
        });
    }

    /// A change the user just made: like `call`, and the page is not reloaded by its echo events.
    pub fn write<T, F, Fut>(&self, f: F, ok: impl FnOnce(T) + 'static)
    where
        T: Send + 'static,
        F: FnOnce(Client) -> Fut + Send + 'static,
        Fut: Future<Output = Result<T, Error>> + Send + 'static,
    {
        self.quiet_until.set(Some(Instant::now() + ECHO));
        self.call(f, ok);
    }

    /// True while events are likely echoes of a recent write.
    pub fn echoing(&self) -> bool {
        self.quiet_until.get().is_some_and(|t| Instant::now() < t)
    }

    /// Asks before something that cannot be undone from here; runs `yes` on confirm.
    pub fn confirm(&self, heading: &str, body: &str, action: &str, yes: impl Fn() + 'static) {
        let d = adw::AlertDialog::new(Some(heading), Some(body));
        d.add_responses(&[("cancel", "Cancel"), ("ok", action)]);
        d.set_response_appearance("ok", adw::ResponseAppearance::Destructive);
        d.set_default_response(Some("cancel"));
        d.set_close_response("cancel");
        d.connect_response(None, move |_, r| {
            if r == "ok" {
                yes();
            }
        });
        d.present(Some(&self.window));
    }
}

/// Core events on the GTK thread, so open pages follow changes made elsewhere (CLI, shells, presets).
pub fn events(on: impl Fn(Event) + 'static) {
    let (tx, rx) = async_channel::unbounded();
    rt().spawn(async move {
        let Ok(c) = client().await else { return };
        let Ok(s) = c.events().await else { return };
        let mut s = std::pin::pin!(s);
        while let Some(e) = s.next().await {
            if tx.send(e).await.is_err() {
                break;
            }
        }
    });
    glib::spawn_future_local(async move {
        while let Ok(e) = rx.recv().await {
            on(e);
        }
    });
}
