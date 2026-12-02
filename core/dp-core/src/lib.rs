//! dp-core: crate root; re-exports the public API (Core, Event, Error).

mod api;
mod bus;
mod clock;
mod core;
mod error;
pub mod objects;
mod ring;
mod scheduler;
pub mod settings;
mod store;

pub use crate::api::METHODS;
pub use crate::bus::{Event, SubscriptionId};
pub use crate::clock::now_ms;
pub use crate::core::Core;
pub use crate::error::Error;

/// API version from api/dockplus.api.toml; bump together.
pub const API_VERSION: u32 = 1;
