//! Pointer over / off a layer surface. iced's mouse_area misses leaving (on CursorLeft the cursor has no position, so
//! on_exit never fires and its hovered flag sticks), and our surfaces are one mouse_area each, so the surface's own
//! crossing is the hover. A resize makes the compositor send leave + enter to each of iced's pointer objects,
//! interleaved, so the last crossing can be a stale leave: any motion over the surface counts as inside again.

use std::cell::Cell;
use std::time::{Duration, Instant};

use cosmic::iced::{event, mouse, Event, Subscription};

/// True when the pointer is over this app's surface (entered or moved, so it repeats), false when it left.
pub fn subscription() -> Subscription<bool> {
    event::listen_with(|e, _status, _window| match e {
        Event::Mouse(mouse::Event::CursorEntered | mouse::Event::CursorMoved { .. }) => Some(true),
        Event::Mouse(mouse::Event::CursorLeft) => Some(false),
        _ => None,
    })
}

/// Just after our own resize, a leave is the compositor re-sending crossings (iced reports the stale leave but not the
/// enter that follows it, and a still pointer sends no motion to correct it): such leaves are ignored.
#[derive(Debug, Default)]
pub struct Settle(Cell<Option<Instant>>);

const SETTLE: Duration = Duration::from_millis(400);

impl Settle {
    pub fn resized(&self) {
        self.0.set(Some(Instant::now()));
    }

    pub fn stale_leave(&self) -> bool {
        self.0.get().is_some_and(|t| t.elapsed() < SETTLE)
    }
}
