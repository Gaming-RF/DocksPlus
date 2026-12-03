//! COSMIC clipboard Wayland plumbing: one connection with ext-data-control-v1 devices per seat and toplevel info,
//! polled so the thread can also take "put this on the clipboard" requests (clip_source.rs).

use std::os::fd::AsRawFd;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use cosmic::cctk::cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::State as TopState;
use cosmic::cctk::sctk::{
    self,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    seat::{Capability, SeatHandler, SeatState},
};
use cosmic::cctk::toplevel_info::{ToplevelInfoHandler, ToplevelInfoState};
use cosmic::cctk::wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_output, wl_seat},
    Connection, Dispatch, Proxy, QueueHandle,
};
use cosmic::cctk::wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::ExtDataControlDeviceV1,
    ext_data_control_manager_v1::ExtDataControlManagerV1,
    ext_data_control_source_v1::ExtDataControlSourceV1,
};
use cosmic::cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use tokio::sync::mpsc::UnboundedSender;

use crate::clip_capture::Copy;
use crate::clip_source::Put;

/// How often the loop looks for "put" requests when the compositor is quiet.
const POLL_MS: i32 = 150;

pub struct Data {
    registry: RegistryState,
    pub own_until: Instant,
    pub seats: SeatState,
    pub output: OutputState,
    pub info: Option<ToplevelInfoState>,
    pub manager: ExtDataControlManagerV1,
    /// Seats that have a data device already.
    pub devices: Vec<(wl_seat::WlSeat, ExtDataControlDeviceV1)>,
    pub tx: UnboundedSender<Copy>,
    /// The data source we offer while an item from the history is on the clipboard.
    pub source: Option<ExtDataControlSourceV1>,
    pub conn: Connection,
}

impl Data {
    fn add_seat(&mut self, seat: &wl_seat::WlSeat, qh: &QueueHandle<Self>) {
        if !self.devices.iter().any(|(s, _)| s == seat) {
            let d = self.manager.get_data_device(seat, qh, ());
            self.devices.push((seat.clone(), d));
        }
    }

    pub fn focused_app(&self) -> String {
        self.info
            .as_ref()
            .and_then(|i| {
                i.toplevels()
                    .find(|t| t.state.contains(&TopState::Activated))
                    .map(|t| t.app_id.clone())
            })
            .unwrap_or_default()
    }
}

impl Dispatch<ExtDataControlManagerV1, ()> for Data {
    fn event(
        _: &mut Self,
        _: &ExtDataControlManagerV1,
        _: <ExtDataControlManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl SeatHandler for Data {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        self.add_seat(&seat, qh);
    }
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

impl ProvidesRegistryState for Data {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    sctk::registry_handlers!(OutputState, SeatState);
}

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
        self.info.as_mut().expect("toplevel info bound")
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
    }
}

sctk::delegate_registry!(Data);
sctk::delegate_seat!(Data);
sctk::delegate_output!(Data);
cosmic::cctk::delegate_toplevel_info!(Data);

/// Captures (and puts) until the compositor goes away. Err when it has no ext-data-control-v1.
pub fn run(tx: UnboundedSender<Copy>, puts: Receiver<Put>) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) = registry_queue_init::<Data>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let manager: ExtDataControlManagerV1 = globals.bind(&qh, 1..=1, ()).map_err(|_| {
        "the compositor has no ext-data-control-v1 (on COSMIC set COSMIC_DATA_CONTROL_ENABLED=1)".to_string()
    })?;
    let registry = RegistryState::new(&globals);
    let info = ToplevelInfoState::try_new(&registry, &qh);
    let mut data = Data {
        seats: SeatState::new(&globals, &qh),
        output: OutputState::new(&globals, &qh),
        registry,
        own_until: Instant::now(),
        info,
        manager,
        devices: vec![],
        tx,
        source: None,
        conn: conn.clone(),
    };
    // Seats already there at start up: one data device each (new_seat covers ones that come later).
    for seat in data.seats.seats().collect::<Vec<_>>() {
        data.add_seat(&seat, &qh);
    }
    loop {
        queue
            .dispatch_pending(&mut data)
            .map_err(|e| e.to_string())?;
        while let Ok(p) = puts.try_recv() {
            data.put(p, &qh);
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
        let n = unsafe { libc::poll(fds.as_mut_ptr(), 1, POLL_MS) };
        if n > 0 {
            guard.read().map_err(|e| e.to_string())?;
        }
    }
}
