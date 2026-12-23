//! dp-core: crate root; re-exports the public API (Core, Event, Error).

mod activities;
mod api;
mod api_art;
mod api_calendar;
mod api_clip_list;
mod api_clipboard;
mod api_dock;
mod api_island;
mod api_jobs;
mod api_lyrics;
mod api_lyrics_key;
mod api_preset;
mod api_screentime;
mod api_settings;
mod api_shelf;
mod api_tiles;
mod api_timer;
mod api_todo;
mod api_tools;
mod api_unlock;
mod api_widget_faces;
mod api_widgets;
mod blobs;
mod bus;
mod clock;
mod core;
mod error;
mod folders;
mod lyrics_spicy;
pub mod objects;
mod private_files;
mod provider_hub;
mod ring;
mod scheduler;
pub mod settings;
mod settings_modules;
mod settings_recover;
mod store;

pub use crate::activities::Activity;
pub use crate::api::METHODS;
pub use crate::api_art::ArtFetch;
pub use crate::api_jobs::{JobRun, JobSpec};
pub use crate::api_lyrics::{from_answer as lrc_lyrics, Lyrics, LyricsFetch, LyricsQuery};
pub use crate::api_lyrics_key::KeyChange;
pub use crate::bus::{Event, SubscriptionId};
pub use crate::clock::now_ms;
pub use crate::core::{Core, MediaControl};
pub use crate::error::Error;
pub use crate::lyrics_spicy::{is_spicy_id, spicy_lyrics, spicy_match};

/// API version from api/dockplus.api.toml; bump together.
pub const API_VERSION: u32 = 1;
