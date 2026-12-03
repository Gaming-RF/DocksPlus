//! Core handle: owns store, settings, surfaces and providers behind one lock, the event bus, scheduler + hub threads.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::activities;
use crate::api;
use crate::api_calendar::CalEvent;
use crate::api_lyrics::{Lyrics, LyricsFetch};
use crate::api_tools::AwakeState;
use crate::bus::{Bus, Event, SubscriptionId};
use crate::clock::now_ms;
use crate::error::Error;
use crate::provider_hub::{self, Hub};
use crate::ring::Surfaces;
use crate::scheduler;
use crate::settings::Settings;
use crate::store::Store;

pub(crate) struct State {
    pub store: Store,
    pub surfaces: Surfaces,
    pub seq: u64,
    pub hub: Hub,
    pub settings: Settings,
    /// None for in-memory cores: settings changes are not saved.
    pub settings_path: Option<PathBuf>,
    /// Clipboard image blobs (content-addressed PNG files).
    pub blob_dir: PathBuf,
    /// Current `NowPlaying` (JSON) from the platform media backend; None = nothing playing or paused.
    pub media: Option<serde_json::Value>,
    pub media_control: Option<MediaControl>,
    /// island.activities as last sent (change detection).
    pub activities: serde_json::Value,
    pub awake: AwakeState,
    /// Upcoming events from a shell's calendar (calendar.set_events), soonest first.
    pub calendar: Vec<CalEvent>,
    /// Lyrics of the last asked-for track, and the platform fetcher.
    pub lyrics: Option<Lyrics>,
    pub lyrics_fetch: Option<LyricsFetch>,
    /// Accessory name -> when it was first seen connected (the headphones activity shows briefly).
    pub device_seen: std::collections::BTreeMap<String, i64>,
    /// The app in focus since when (screen time); written to the usage table when focus moves.
    pub focus: Option<crate::objects::usage::Usage>,
    /// Widget job results (git, http, gh, shell) and the platform runner.
    pub jobs: std::collections::BTreeMap<String, crate::api_jobs::JobEntry>,
    pub job_run: Option<crate::api_jobs::JobRun>,
}

/// Platform media backend's control hook: (player, action, position_ms) -> Ok or a message.
pub type MediaControl = Arc<dyn Fn(&str, &str, Option<u64>) -> Result<(), String> + Send + Sync>;

impl State {
    /// In-memory state with the clipboard module on, for unit tests.
    #[cfg(test)]
    pub fn for_test() -> Self {
        let mut settings = Settings::default();
        settings.modules.insert("clipboard".into(), true);
        State {
            store: Store::in_memory().unwrap(),
            surfaces: Surfaces::default(),
            seq: 0,
            hub: Hub::new(),
            settings,
            settings_path: None,
            blob_dir: std::env::temp_dir().join("dockplus-unit"),
            media: None,
            media_control: None,
            activities: serde_json::Value::Null,
            awake: AwakeState::default(),
            calendar: vec![],
            lyrics: None,
            lyrics_fetch: None,
            device_seen: Default::default(),
            focus: None,
            jobs: Default::default(),
            job_run: None,
        }
    }

    pub fn save_settings(&self) -> Result<(), Error> {
        match &self.settings_path {
            Some(p) => self.settings.save(p),
            None => Ok(()),
        }
    }
}

impl State {
    /// Short unique id: millis + per-process sequence, base 36-ish hex.
    pub fn new_id(&mut self, prefix: &str, now: i64) -> String {
        self.seq += 1;
        format!(
            "{prefix}{now:x}{:x}{:03x}",
            std::process::id() & 0xfff,
            self.seq & 0xfff
        )
    }
}

pub(crate) struct Shared {
    pub state: Mutex<State>,
    pub bus: Bus,
    /// Wakes the scheduler (timer or clipboard-expiry deadlines changed).
    pub wake: Condvar,
    /// Wakes the provider hub (watches changed).
    pub hub_wake: Condvar,
    pub stop: AtomicBool,
}

impl Shared {
    pub fn emit_all(&self, events: Vec<(&'static str, serde_json::Value)>) {
        let touched = events.iter().any(|(t, _)| activities::touches(t));
        for (topic, payload) in events {
            self.bus.emit(topic, payload);
        }
        if touched {
            activities::refresh(self);
        }
    }
}

pub struct Core {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl Core {
    /// Opens the db at `path`; settings.toml and the clipboard/ blob folder live beside it.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let settings_path = dir.join("settings.toml");
        let settings = Settings::load(&settings_path)?;
        Self::start(
            Store::open(path)?,
            settings,
            Some(settings_path),
            dir.join("clipboard"),
        )
    }

    /// For tests: nothing persists (blobs go to a fresh temp folder).
    pub fn in_memory() -> Result<Self, Error> {
        Self::in_memory_with(Settings::default())
    }

    pub fn in_memory_with(settings: Settings) -> Result<Self, Error> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let blobs = std::env::temp_dir().join(format!("dockplus-test-{}-{n}", std::process::id()));
        Self::start(Store::in_memory()?, settings, None, blobs)
    }

    fn start(
        store: Store,
        settings: Settings,
        settings_path: Option<PathBuf>,
        blob_dir: PathBuf,
    ) -> Result<Self, Error> {
        let mut state = State {
            store,
            surfaces: Surfaces::default(),
            seq: 0,
            hub: Hub::new(),
            settings,
            settings_path,
            blob_dir,
            media: None,
            media_control: None,
            activities: serde_json::json!([]),
            awake: AwakeState::default(),
            calendar: vec![],
            lyrics: None,
            lyrics_fetch: None,
            device_seen: Default::default(),
            focus: None,
            jobs: Default::default(),
            job_run: None,
        };
        crate::api_clipboard::prune(&mut state, now_ms())?; // retention may have passed while we were off
        let shared = Arc::new(Shared {
            state: Mutex::new(state),
            bus: Bus::default(),
            wake: Condvar::new(),
            hub_wake: Condvar::new(),
            stop: AtomicBool::new(false),
        });
        let spawn = |name: &str, f: fn(Arc<Shared>)| {
            let s = shared.clone();
            std::thread::Builder::new()
                .name(name.into())
                .spawn(move || f(s))
                .expect("spawn core thread")
        };
        let threads = vec![
            spawn("dp-scheduler", scheduler::run),
            spawn("dp-providers", provider_hub::run),
        ];
        Ok(Core { shared, threads })
    }

    /// Run one API method (see api/dockplus.api.toml) with JSON args; returns JSON.
    pub fn call(&self, method: &str, args_json: &str) -> Result<String, Error> {
        let args: serde_json::Value = if args_json.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(args_json)?
        };
        let outcome = {
            let mut st = self.shared.state.lock().unwrap();
            api::dispatch(&mut st, method, args, now_ms())?
        };
        if outcome.reschedule {
            self.shared.wake.notify_all();
        }
        if outcome.wake_hub {
            self.shared.hub_wake.notify_all();
        }
        self.shared.emit_all(outcome.events);
        if matches!(method, "surface.visible" | "provider.watch") {
            activities::refresh(&self.shared); // an unwatched battery stops counting as charging
        }
        Ok(outcome.reply.to_string())
    }

    /// The platform media backend reports the current player (None = no track); emits media.changed.
    pub fn set_media(&self, now: Option<serde_json::Value>) {
        {
            let mut st = self.shared.state.lock().unwrap();
            if st.media == now {
                return;
            }
            st.media = now.clone();
        }
        let payload = serde_json::json!({ "now": now });
        self.shared.emit_all(vec![("media.changed", payload)]);
    }

    /// Installs the platform media backend's control hook (media.control calls it).
    pub fn set_media_control(&self, f: MediaControl) {
        self.shared.state.lock().unwrap().media_control = Some(f);
    }

    /// Installs the platform lyrics fetcher (lyrics.now calls it once per track).
    pub fn set_lyrics_fetch(&self, f: LyricsFetch) {
        self.shared.state.lock().unwrap().lyrics_fetch = Some(f);
    }

    /// The fetcher's answer for `track`; emits lyrics.changed (dropped if the track changed meanwhile).
    pub fn set_lyrics(&self, track: &str, synced: Option<&str>, plain: Option<&str>) {
        let l = crate::api_lyrics::from_answer(track, synced, plain);
        {
            let mut st = self.shared.state.lock().unwrap();
            if st.lyrics.as_ref().map(|l| l.track.as_str()) != Some(track) {
                return;
            }
            st.lyrics = Some(l.clone());
        }
        let v = serde_json::to_value(&l).unwrap_or_default();
        self.shared.emit_all(vec![("lyrics.changed", v)]);
    }

    /// Installs the platform job runner (developer widgets: git, http, gh, commands).
    pub fn set_job_run(&self, f: crate::api_jobs::JobRun) {
        self.shared.state.lock().unwrap().job_run = Some(f);
    }

    /// A job's result; emits widgets.data so shells redraw.
    pub fn set_job(&self, key: &str, result: serde_json::Value) {
        let now = crate::clock::now_ms();
        crate::api_jobs::done(&mut self.shared.state.lock().unwrap(), key, result, now);
        self.shared
            .emit_all(vec![("widgets.data", serde_json::json!({ "key": key }))]);
    }

    pub fn subscribe(&self, f: impl Fn(&Event) + Send + Sync + 'static) -> SubscriptionId {
        self.shared.bus.subscribe(f)
    }

    pub fn unsubscribe(&self, id: SubscriptionId) {
        self.shared.bus.unsubscribe(id)
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // Set the flag under the lock: each thread holds it from its stop check until it waits,
        // so the notify below cannot slip into that gap and be lost (that hung Drop forever).
        {
            let _guard = self.shared.state.lock().unwrap();
            self.shared.stop.store(true, Ordering::SeqCst);
        }
        self.shared.wake.notify_all();
        self.shared.hub_wake.notify_all();
        for h in self.threads.drain(..) {
            let _ = h.join();
        }
    }
}
