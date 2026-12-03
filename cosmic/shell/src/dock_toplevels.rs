//! COSMIC dock running apps: a Wayland thread reads ext_foreign_toplevel_list + zcosmic_toplevel_info and reports windows per app id;
//! `focus` asks it to bring an app's next window forward (zcosmic_toplevel_manager).

use std::collections::BTreeMap;
use std::hash::Hash;
use std::os::fd::AsRawFd;
use std::sync::mpsc::{self as std_mpsc, Receiver};
use std::sync::Mutex;
use std::thread;

use cosmic::cctk::sctk::{
    self,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    seat::{Capability, SeatHandler, SeatState},
};
use cosmic::cctk::toplevel_management::{ToplevelManagerHandler, ToplevelManagerState};
use cosmic::cctk::toplevel_info::{ToplevelInfoHandler, ToplevelInfoState};
use cosmic::cctk::wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_output, wl_seat},
    Connection, QueueHandle, WEnum,
};
use cosmic::cctk::cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1 as Caps;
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

/// The Wayland thread's end of `focus` (set while the thread runs).
static FOCUS: Mutex<Option<std_mpsc::Sender<String>>> = Mutex::new(None);

/// Bring the app's next window forward (cycling on repeat clicks). False when the dock cannot (then it launches).
pub fn focus(app_id: &str) -> bool {
    FOCUS
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|tx| tx.send(key(app_id)).is_ok()))
        .unwrap_or(false)
}

const POLL_MS: i32 = 100;

struct Data {
    output: OutputState,
    seats: SeatState,
    manager: Option<ToplevelManagerState>,
    registry: RegistryState,
    info: ToplevelInfoState,
    tx: mpsc::UnboundedSender<Running>,
    last: Running,
}

impl Data {
    /// Activates the app's window after the focused one (the first when none of its windows has focus).
    fn focus(&mut self, app: &str) {
        let (Some(m), Some(seat)) = (&self.manager, self.seats.seats().next()) else {
            return;
        };
        let wins: Vec<_> = self
            .info
            .toplevels()
            .filter(|t| key(&t.app_id) == app)
            .collect();
        let at = wins
            .iter()
            .position(|t| t.state.contains(&TopState::Activated))
            .map_or(0, |i| (i + 1) % wins.len());
        if let Some(handle) = wins.get(at).and_then(|t| t.cosmic_toplevel.clone()) {
            m.manager.activate(&handle, &seat);
        }
    }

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
    sctk::registry_handlers!(OutputState, SeatState);
}

// A seat is needed only to name in activate requests.
impl SeatHandler for Data {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        _: Capability,
    ) {
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        _: Capability,
    ) {
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl ToplevelManagerHandler for Data {
    fn toplevel_manager_state(&mut self) -> &mut ToplevelManagerState {
        self.manager.as_mut().expect("bound before use")
    }
    fn capabilities(&mut self, _: &Connection, _: &QueueHandle<Self>, _: Vec<WEnum<Caps>>) {}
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
sctk::delegate_seat!(Data);
cosmic::cctk::delegate_toplevel_manager!(Data);
cosmic::cctk::delegate_toplevel_info!(Data);

/// Runs until the compositor goes away; Err when it offers no toplevel info (then the dock just shows no dots).
fn watch(tx: mpsc::UnboundedSender<Running>, asks: Receiver<String>) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) = registry_queue_init(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let registry = RegistryState::new(&globals);
    let info = ToplevelInfoState::try_new(&registry, &qh).ok_or("no toplevel info protocol")?;
    let mut data = Data {
        output: OutputState::new(&globals, &qh),
        seats: SeatState::new(&globals, &qh),
        manager: ToplevelManagerState::try_new(&registry, &qh),
        registry,
        info,
        tx,
        last: Running::default(),
    };
    if std::env::var_os("DOCKPLUS_DOCK_TRACE").is_some() {
        eprintln!(
            "dockplus dock: window focus {}",
            if data.manager.is_some() {
                "available"
            } else {
                "unavailable"
            }
        );
    }
    // Polled (not blocking) so focus requests from the dock are seen within POLL_MS.
    loop {
        queue
            .dispatch_pending(&mut data)
            .map_err(|e| e.to_string())?;
        if data.tx.is_closed() {
            return Ok(());
        }
        while let Ok(app) = asks.try_recv() {
            data.focus(&app);
        }
        conn.flush().map_err(|e| e.to_string())?;
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let mut fds = [libc::pollfd {
            fd: guard.connection_fd().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        }];
        // SAFETY: one valid pollfd for the connection's socket, which outlives the call.
        if unsafe { libc::poll(fds.as_mut_ptr(), 1, POLL_MS) } > 0 {
            guard.read().map_err(|e| e.to_string())?;
        }
    }
}

#[derive(Hash)]
struct Key;

pub fn subscription() -> Subscription<Running> {
    Subscription::run_with(Key, |_| {
        stream::channel(8, async move |mut out| {
            let (tx, mut rx) = mpsc::unbounded();
            let (ask_tx, asks) = std_mpsc::channel();
            if let Ok(mut g) = FOCUS.lock() {
                *g = Some(ask_tx);
            }
            thread::spawn(move || {
                if let Err(e) = watch(tx, asks) {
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
