//! COSMIC Island: a top-centre layer-shell pill; hover (200 ms) or click grows it into the tab panel. Keyboard: island_keyboard.rs.

use std::time::Duration;

use cosmic::app::{Core, Task};
use cosmic::iced::platform_specific::runtime::wayland::layer_surface::{
    IcedMargin, SctkLayerSurfaceSettings,
};
use cosmic::iced::platform_specific::shell::commands::layer_surface::{
    get_layer_surface, Anchor, KeyboardInteractivity, Layer,
};
use cosmic::iced::widget::text_editor;
use cosmic::iced::window::Id;
use cosmic::iced::Subscription;
use cosmic::Element;
use dp_client::{Activity, Note, NowPlaying, Timer};

use crate::core_link::{self, CoreMsg, Link, Plan};
use crate::island_tasks::{after, Loaded};
use crate::island_view;

pub const SURFACE: &str = "cosmic-island";
const DWELL: Duration = Duration::from_millis(200);
pub const LEAVE: Duration = Duration::from_millis(300);
pub const SAVE: Duration = Duration::from_millis(400);
pub const COMPACT: (u32, u32) = (240, 34);
pub const EXPANDED: (u32, u32) = (600, 300);
/// Tabs built on COSMIC so far (catalog/island-tabs.toml ids), in catalog order.
pub const BUILT: &[&str] = &["home", "now_playing", "timer", "clipboard", "notes"];

pub struct Island {
    core: Core,
    pub surface: Id,
    pub link: Option<Link>,
    pub expanded: bool,
    pub typing: bool,
    /// The surface's keyboard mode now (on-demand only while Notes shows).
    pub kb_on_demand: bool,
    pub hovered: bool,
    pub hover_gen: u64,
    pub settle: crate::pointer_crossing::Settle,
    pub tabs: Vec<String>,
    pub tab: String,
    pub activities: Vec<Activity>,
    pub media: Option<NowPlaying>,
    pub timers: Vec<Timer>,
    pub note: Option<Note>,
    pub editor: text_editor::Content,
    pub edit_gen: u64,
    pub creating: bool,
    pub error: Option<String>,
    /// Newest copies (Clipboard tab).
    pub clips: Vec<dp_client::ClipItem>,
    /// Little signs that are on, and the one showing now (icon, label).
    pub signs_on: Vec<String>,
    pub sign: Option<(&'static str, String)>,
    pub sign_gen: u64,
}

#[derive(Debug, Clone)]
pub enum Message {
    Core(CoreMsg),
    Enter,
    Exit,
    Dwell(u64),
    Leave(u64),
    Toggle,
    Tick,
    Tab(String),
    Media(&'static str),
    StartTimer(u64),
    TimerAction(String, &'static str),
    /// Keyboard focus came (true) or went / Esc (false): see island_keyboard.rs.
    KeyFocus(bool),
    Edit(text_editor::Action),
    /// Debounced save of the note text (generation).
    Save(u64),
    Created(Note),
    Loaded(Box<Loaded>),
    Done,
    Failed(String),
    /// Copy this history item again (the COSMIC clipboard helper puts it on the clipboard).
    ClipUse(String),
    Sign(&'static str, String),
    SignOff(u64),
}

impl cosmic::Application for Island {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "io.github.gaming_rf.DockPlus.Island";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let surface = Id::unique();
        let island = Island {
            core,
            surface,
            link: None,
            expanded: false,
            typing: false,
            kb_on_demand: false,
            hovered: false,
            hover_gen: 0,
            settle: Default::default(),
            tabs: vec!["home".into()],
            tab: "home".into(),
            activities: vec![],
            media: None,
            timers: vec![],
            note: None,
            editor: text_editor::Content::new(),
            edit_gen: 0,
            creating: false,
            error: None,
            clips: vec![],
            signs_on: vec![],
            sign: None,
            sign_gen: 0,
        };
        let settings = SctkLayerSurfaceSettings {
            id: surface,
            // Overlay: stays visible beside full-screen apps. No exclusive zone: never pushes windows.
            layer: Layer::Overlay,
            keyboard_interactivity: KeyboardInteractivity::None,
            anchor: Anchor::TOP,
            namespace: "dockplus-island".into(),
            margin: IcedMargin {
                top: 4,
                ..Default::default()
            },
            size: Some((Some(COMPACT.0), Some(COMPACT.1))),
            exclusive_zone: 0,
            ..Default::default()
        };
        (island, get_layer_surface(settings))
    }

    fn view(&self) -> Element<'_, Message> {
        island_view::view(self)
    }

    fn view_window(&self, _id: Id) -> Element<'_, Message> {
        island_view::view(self)
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style()) // transparent around the black shapes
    }

    fn subscription(&self) -> Subscription<Message> {
        let plan = Plan {
            timers: false,
            watch: &["battery"],
            watch_surface: SURFACE,
        };
        let mut subs = vec![core_link::subscription(plan).map(Message::Core)];
        subs.extend(crate::island_signs::subscriptions(&self.signs_on));
        if self.kb_on_demand {
            subs.push(crate::island_keyboard::subscription());
        }
        subs.push(crate::pointer_crossing::subscription().map(|inside| {
            if inside {
                Message::Enter
            } else {
                Message::Exit
            }
        }));
        let counting = self
            .activities
            .iter()
            .take(2)
            .any(|a| a.ends_at_ms.is_some())
            || (self.expanded
                && (self.timers.iter().any(|t| t.state == "running")
                    || self.media.as_ref().is_some_and(|m| m.playing)));
        if counting {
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
                return Self::load(c);
            }
            Message::Core(CoreMsg::Event(ev)) => self.on_event(*ev),
            Message::Core(CoreMsg::Disconnected(e)) => {
                self.link = None;
                self.activities.clear();
                self.error = Some(e);
            }
            Message::Loaded(l) => {
                self.set_tabs(l.tabs);
                self.activities = l.activities;
                self.media = l.media;
                self.timers = l.timers;
                self.clips = l.clips;
                self.signs_on = l.signs;
                if !self.typing {
                    self.editor =
                        text_editor::Content::with_text(l.note.as_ref().map_or("", |n| &n.body));
                    self.note = l.note;
                }
            }
            Message::Enter if self.hovered => {}
            Message::Enter => {
                self.hovered = true;
                self.hover_gen += 1;
                if !self.expanded {
                    return after(DWELL, Message::Dwell(self.hover_gen));
                }
            }
            Message::Exit if self.settle.stale_leave() => {}
            Message::Exit => {
                self.hovered = false;
                self.hover_gen += 1;
                return after(LEAVE, Message::Leave(self.hover_gen));
            }
            Message::Dwell(g) if g == self.hover_gen && self.hovered && !self.expanded => {
                return self.resize(true)
            }
            Message::Leave(g)
                if g == self.hover_gen && !self.hovered && !self.typing && self.expanded =>
            {
                return self.resize(false)
            }
            Message::Dwell(_) | Message::Leave(_) | Message::Tick | Message::Done => {}
            Message::Toggle => return self.resize(!self.expanded),
            Message::Tab(t) => {
                self.tab = t;
                return self.keyboard_mode();
            }
            Message::Media(action) => {
                return self.call(move |c| async move { c.media_control(action, None).await })
            }
            Message::StartTimer(min) => {
                let label = format!("{min} min");
                return self.call(move |c| async move {
                    c.timer_start(&label, min * 60_000, SURFACE).await
                });
            }
            Message::TimerAction(id, action) => {
                return self.call(move |c| async move {
                    match action {
                        "pause" => c.timer_pause(&id).await.map(|_| ()),
                        "resume" => c.timer_resume(&id).await.map(|_| ()),
                        "dismiss" => c.timer_dismiss(&id).await.map(|_| ()),
                        _ => c.timer_cancel(&id).await.map(|_| ()),
                    }
                })
            }
            Message::KeyFocus(f) => return self.on_key_focus(f),
            Message::Edit(action) => {
                let edits = action.is_edit();
                self.editor.perform(action);
                if edits {
                    self.edit_gen += 1;
                    return after(SAVE, Message::Save(self.edit_gen));
                }
            }
            Message::Save(g) if g == self.edit_gen => return self.save_note(),
            Message::Save(_) => {}
            Message::Created(n) => {
                self.creating = false;
                let later = self.editor.text() != n.body;
                self.note = Some(n);
                if later {
                    return self.save_note(); // typed on while it was being created
                }
            }
            Message::Failed(e) => self.error = Some(e),
            m @ (Message::Sign(..) | Message::SignOff(_)) => return self.on_sign(m),
            Message::ClipUse(id) => {
                return self.call(move |c| async move { c.clipboard_use(&id).await });
            }
        }
        Task::none()
    }
}
