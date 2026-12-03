//! COSMIC Dock: a layer-shell bar on the screen edge (exclusive zone) with pinned apps, folders and widget tiles from the core.

use std::collections::HashMap;
use std::time::Duration;

use cosmic::app::{Core, Task};
use cosmic::iced::platform_specific::runtime::wayland::layer_surface::SctkLayerSurfaceSettings;
use cosmic::iced::platform_specific::shell::commands::layer_surface::{
    get_layer_surface, Anchor, KeyboardInteractivity, Layer,
};
use cosmic::iced::window::Id;
use cosmic::iced::Subscription;
use cosmic::Element;
use dp_client::{DockItem, DockState, FileEntry, NowPlaying, Timer};

use crate::core_link::{self, CoreMsg, Link, Plan};
use crate::dock_apps::{self, App};
use crate::dock_toplevels::{self, Running};
use crate::dock_view;

pub const SURFACE: &str = "cosmic-dock";
const HOLD: Duration = Duration::from_millis(350);
/// How long an auto-hiding dock waits after the pointer leaves.
const HIDE_AFTER: Duration = Duration::from_millis(700);
/// What is left of an auto-hidden dock: a strip on the edge that brings it back.
pub const STRIP: u32 = 4;
/// Space between the shown dock and the screen edge (padding inside the surface).
pub const EDGE_GAP: u32 = 4;
pub const PAD: u32 = 8;
pub const GAP: u32 = 6;
pub const CARD: (u32, u32) = (420, 340);
/// Providers each built tile needs for its face.
pub const TILE_WATCH: &[(&str, &str)] = &[
    ("battery", "battery"),
    ("activity", "cpu"),
    ("storage", "disk"),
    ("network", "net"),
];

pub struct Dock {
    core: Core,
    pub surface: Id,
    pub link: Option<Link>,
    pub state: Option<DockState>,
    pub apps: HashMap<String, App>,
    pub timers: Vec<Timer>,
    pub media: Option<NowPlaying>,
    /// Latest provider samples by provider id (faces and cards read them).
    pub samples: HashMap<&'static str, serde_json::Value>,
    pub card: Option<String>,
    pub files: Vec<FileEntry>,
    pub press_gen: u64,
    pub held: bool,
    pub error: Option<String>,
    /// Open windows per app (dots under icons).
    pub running: Running,
    /// Auto-hide: shrunk to the edge strip.
    pub hidden: bool,
    hover_gen: u64,
    pub settle: crate::pointer_crossing::Settle,
}

#[derive(Debug, Clone)]
pub enum Message {
    Core(CoreMsg),
    State(Box<DockState>),
    Apps(HashMap<String, App>),
    Timers(Vec<Timer>),
    Media(Option<NowPlaying>),
    Files(Vec<FileEntry>),
    Launch(String),
    /// Widget or folder tile pressed / released / held (350 ms) -> card.
    Press(DockItem),
    Release(DockItem),
    Hold(DockItem, u64),
    CloseCard,
    MediaCtl(&'static str),
    StartTimer(u64),
    Tick,
    Done,
    Failed(String),
    Running(Running),
    /// Pointer entered / left the dock (auto-hide).
    Enter,
    Leave,
    Hide(u64),
}

impl cosmic::Application for Dock {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "io.github.gaming_rf.DockPlus.Dock";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let surface = Id::unique();
        let dock = Dock {
            core,
            surface,
            link: None,
            state: None,
            apps: HashMap::new(),
            timers: vec![],
            media: None,
            samples: HashMap::new(),
            card: None,
            files: vec![],
            press_gen: 0,
            held: false,
            error: None,
            running: Running::default(),
            hidden: false,
            hover_gen: 0,
            settle: Default::default(),
        };
        let settings = SctkLayerSurfaceSettings {
            id: surface,
            layer: Layer::Top,
            keyboard_interactivity: KeyboardInteractivity::None,
            anchor: Anchor::BOTTOM,
            namespace: "dockplus-dock".into(),
            size: Some((Some(200), Some(64))),
            exclusive_zone: 64,
            ..Default::default()
        };
        (dock, get_layer_surface(settings))
    }

    fn view(&self) -> Element<'_, Message> {
        dock_view::view(self)
    }

    fn view_window(&self, _id: Id) -> Element<'_, Message> {
        dock_view::view(self)
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn subscription(&self) -> Subscription<Message> {
        let plan = Plan {
            timers: false,
            watch: &[],
            watch_surface: SURFACE,
        };
        let mut subs = vec![
            core_link::subscription(plan).map(Message::Core),
            dock_toplevels::subscription().map(Message::Running),
            crate::pointer_crossing::subscription().map(|inside| {
                if inside {
                    Message::Enter
                } else {
                    Message::Leave
                }
            }),
        ];
        if self.timers.iter().any(|t| t.state == "running")
            || self.media.as_ref().is_some_and(|m| m.playing)
        {
            subs.push(cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Core(CoreMsg::Connected(link, timers)) => {
                let c = link.0.clone();
                self.link = Some(link);
                self.timers = timers;
                self.error = None;
                let (c2, c3) = (c.clone(), c.clone());
                return Task::batch([
                    self.fetch(async move { c.dock_state().await }, |s| {
                        Message::State(Box::new(s))
                    }),
                    self.fetch(async move { c2.timer_list().await }, Message::Timers),
                    self.fetch(async move { c3.media_now().await }, Message::Media),
                ]);
            }
            Message::Core(CoreMsg::Event(ev)) => return self.on_event(*ev),
            Message::Core(CoreMsg::Disconnected(e)) => {
                self.link = None;
                self.error = Some(e);
            }
            Message::State(s) => return self.on_state(*s),
            Message::Apps(a) => {
                self.apps = a;
                return self.resize();
            }
            Message::Timers(t) => self.timers = t,
            Message::Media(m) => self.media = m,
            Message::Files(f) => self.files = f,
            Message::Launch(id) if id.starts_with("file:") => {
                dock_apps::open_path(&id["file:".len()..]);
                self.card = None;
                return self.resize();
            }
            Message::Launch(id) => {
                self.card = None;
                // Already open: bring its (next) window forward instead of starting another copy.
                let raised = self.running.count(&id) > 0 && dock_toplevels::focus(&id);
                if raised {
                    return self.resize();
                }
                if let Some(app) = self.apps.get(&id) {
                    if let Err(e) = dock_apps::launch(app) {
                        self.error = Some(format!("{}: {e}", app.name));
                    }
                }
                return Task::batch([
                    self.resize(),
                    self.call(move |c| async move { c.dock_app_opened(&id).await }),
                ]);
            }
            Message::Press(item) => {
                self.press_gen += 1;
                self.held = false;
                let g = self.press_gen;
                return cosmic::task::future(async move {
                    tokio::time::sleep(HOLD).await;
                    Message::Hold(item, g)
                });
            }
            Message::Hold(item, g) if g == self.press_gen => {
                self.held = true;
                return self.open_card(item);
            }
            Message::Release(item) => {
                self.press_gen += 1; // a pending Hold no longer counts
                if !std::mem::take(&mut self.held) {
                    return self.quick(item);
                }
            }
            Message::CloseCard => {
                self.card = None;
                return self.resize();
            }
            Message::MediaCtl(a) => {
                return self.call(move |c| async move { c.media_control(a, None).await })
            }
            Message::StartTimer(min) => {
                let label = format!("{min} min");
                return self.call(move |c| async move {
                    c.timer_start(&label, min * 60_000, SURFACE).await
                });
            }
            Message::Hold(..) | Message::Tick | Message::Done => {}
            Message::Failed(e) => self.error = Some(e),
            Message::Running(r) => {
                if std::env::var_os("DOCKPLUS_DOCK_TRACE").is_some() {
                    eprintln!(
                        "dockplus dock: running {:?} active {:?}",
                        r.windows, r.active
                    );
                }
                self.running = r;
            }
            Message::Enter => {
                self.hover_gen += 1;
                if std::mem::take(&mut self.hidden) {
                    return self.resize();
                }
            }
            Message::Leave if self.settle.stale_leave() => {}
            Message::Leave if self.autohide() && self.card.is_none() => {
                self.hover_gen += 1;
                let g = self.hover_gen;
                return cosmic::task::future(async move {
                    tokio::time::sleep(HIDE_AFTER).await;
                    Message::Hide(g)
                });
            }
            Message::Hide(g) if g == self.hover_gen && self.autohide() && self.card.is_none() => {
                self.hidden = true;
                return self.resize();
            }
            Message::Leave | Message::Hide(_) => {}
        }
        Task::none()
    }
}
