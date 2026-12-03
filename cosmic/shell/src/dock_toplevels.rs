//! COSMIC dock running apps: a Wayland thread reads ext_foreign_toplevel_list + zcosmic_toplevel_info and reports windows per app id.

use std::collections::BTreeMap;
use std::hash::Hash;
use std::thread;

use cosmic::cctk::sctk::{
    self,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
};
use cosmic::cctk::toplevel_info::{ToplevelInfoHandler, ToplevelInfoState};
use cosmic::cctk::wayland_client::{
    globals::registry_queue_init, protocol::wl_output, Connection, QueueHandle,
};
use cosmic::cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic::cctk::cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::State as TopState;
use cosmic::iced::futures::{channel::mpsc, SinkExt, StreamExt};
use cosmic::iced::{stream, Subscription};

/// Open windows per app id (lower-case, no ".desktop"), and the focused app.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Running {
    pub windows: BTreeMap<String, usize>,
    pub active: Option<String>,
}

/// "org.gnome.Nautilus.desktop" / "Firefox" -> the key Running uses.
pub fn key(id: &str) -> String {
    id.trim_end_matches(".desktop").to_lowercase()
}

impl Running {
    pub fn count(&self, app_id: &str) -> usize {
        self.windows.get(&key(app_id)).copied().unwrap_or(0)
    }
}

struct Data {
    output: OutputState,
    registry: RegistryState,
    info: ToplevelInfoState,
    tx: mpsc::UnboundedSender<Running>,
    last: Running,
}

impl Data {
    fn snapshot(&mut self) {
        let mut r = Running::default();
        for t in self.info.toplevels() {
            if t.app_id.is_empty() {
                continue;
            }
            *r.windows.entry(key(&t.app_id)).or_default() += 1;
            if t.state.contains(&TopState::Activated) {
                r.active = Some(key(&t.app_id));
            }
        }
        if r != self.last {
            self.last = r.clone();
            let _ = self.tx.unbounded_send(r);
        }
    }
}

impl ProvidesRegistryState for Data {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    sctk::registry_handlers!(OutputState);
}

// Outputs are bound only so toplevels can report theirs.
impl OutputHandler for Data {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ToplevelInfoHandler for Data {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState {
        &mut self.info
    }
    fn new_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ExtForeignToplevelHandleV1,
    ) {
    }
    fn update_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ExtForeignToplevelHandleV1,
    ) {
    }
    fn toplevel_closed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ExtForeignToplevelHandleV1,
    ) {
        self.snapshot();
    }
    fn info_done(&mut self, _: &Connection, _: &QueueHandle<Self>) {
        self.snapshot();
    }
}

sctk::delegate_output!(Data);
sctk::delegate_registry!(Data);
cosmic::cctk::delegate_toplevel_info!(Data);

/// Runs until the compositor goes away; Err when it offers no toplevel info (then the dock just shows no dots).
fn watch(tx: mpsc::UnboundedSender<Running>) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) = registry_queue_init(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let registry = RegistryState::new(&globals);
    let info = ToplevelInfoState::try_new(&registry, &qh).ok_or("no toplevel info protocol")?;
    let mut data = Data {
        output: OutputState::new(&globals, &qh),
        registry,
        info,
        tx,
        last: Running::default(),
    };
    loop {
        queue
            .blocking_dispatch(&mut data)
            .map_err(|e| e.to_string())?;
        if data.tx.is_closed() {
            return Ok(());
        }
    }
}

#[derive(Hash)]
struct Key;

pub fn subscription() -> Subscription<Running> {
    Subscription::run_with(Key, |_| {
        stream::channel(8, async move |mut out| {
            let (tx, mut rx) = mpsc::unbounded();
            thread::spawn(move || {
                if let Err(e) = watch(tx) {
                    eprintln!("dockplus dock: running apps unavailable: {e}");
                }
            });
            while let Some(r) = rx.next().await {
                if out.send(r).await.is_err() {
                    break;
                }
            }
            std::future::pending::<()>().await;
        })
    })
}
