//! COSMIC Widgets: one bottom-layer surface per placed desktop widget (under windows), drawing core faces; moved via the CLI.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use cosmic::app::{Core, Task};
use cosmic::iced::platform_specific::runtime::wayland::layer_surface::{
    IcedMargin, SctkLayerSurfaceSettings,
};
use cosmic::iced::platform_specific::shell::commands::layer_surface::{
    destroy_layer_surface, get_layer_surface, set_margin, set_size, Anchor, KeyboardInteractivity,
    Layer,
};
use cosmic::iced::window::Id;
use cosmic::iced::Subscription;
use cosmic::Element;
use dp_client::{Event, WidgetFace, WidgetInstance, WidgetsState};

use crate::core_link::{self, CoreMsg, Link, Plan};
use crate::widgets_view;

pub const SURFACE: &str = "cosmic-widgets";
const LIVE: Duration = Duration::from_secs(2);
const IDLE: Duration = Duration::from_secs(30);

/// design/tokens.json widget_size for S / M / L / XL.
pub fn size_px(size: &str) -> (u32, u32) {
    let t: serde_json::Value =
        serde_json::from_str(include_str!("../../../design/tokens.json")).unwrap_or_default();
    let s = &t["widget_size"][size];
    (
        s[0].as_u64().unwrap_or(170) as u32,
        s[1].as_u64().unwrap_or(170) as u32,
    )
}

pub struct Widgets {
    core: Core,
    link: Option<Link>,
    /// Instance id -> (surface, instance as placed).
    placed: HashMap<String, (Id, WidgetInstance)>,
    pub faces: HashMap<String, WidgetFace>,
    watched: BTreeSet<String>,
    live: bool,
    fetched: Instant,
}

#[derive(Debug, Clone)]
pub enum Message {
    Core(CoreMsg),
    State(WidgetsState),
    Faces(Vec<WidgetFace>),
    Refresh,
    /// Clocks redraw every second between fetches.
    Tick,
    Done,
    Failed(String),
}

impl Widgets {
    /// The face drawn on a surface.
    pub fn face_for(&self, surface: Id) -> Option<&WidgetFace> {
        let (id, _) = self.placed.iter().find(|(_, (s, _))| *s == surface)?;
        self.faces.get(id)
    }

    fn settings(id: Id, w: &WidgetInstance) -> SctkLayerSurfaceSettings {
        let (width, height) = size_px(&w.size);
        SctkLayerSurfaceSettings {
            id,
            layer: Layer::Bottom,
            keyboard_interactivity: KeyboardInteractivity::None,
            anchor: Anchor::TOP | Anchor::LEFT,
            namespace: "dockplus-widget".into(),
            margin: IcedMargin {
                top: w.y as i32,
                left: w.x as i32,
                ..Default::default()
            },
            size: Some((Some(width), Some(height))),
            exclusive_zone: -1, // ignore panels' zones: x/y are from the screen corner
            ..Default::default()
        }
    }

    /// New instances get a surface, gone ones lose it, moved / resized ones are updated.
    fn sync(&mut self, s: WidgetsState) -> Task<Message> {
        let mut tasks = vec![];
        let keep: BTreeSet<&str> = s.instances.iter().map(|w| w.id.as_str()).collect();
        let gone: Vec<String> = self
            .placed
            .keys()
            .filter(|k| !keep.contains(k.as_str()))
            .cloned()
            .collect();
        for id in gone {
            if let Some((surface, _)) = self.placed.remove(&id) {
                tasks.push(destroy_layer_surface(surface));
            }
            self.faces.remove(&id);
        }
        for w in s.instances {
            match self.placed.get_mut(&w.id) {
                None => {
                    let surface = Id::unique();
                    tasks.push(get_layer_surface(Self::settings(surface, &w)));
                    self.placed.insert(w.id.clone(), (surface, w));
                }
                Some((surface, old)) if *old != w => {
                    let (width, height) = size_px(&w.size);
                    let margin = IcedMargin {
                        top: w.y as i32,
                        left: w.x as i32,
                        ..Default::default()
                    };
                    tasks.push(set_margin(
                        *surface,
                        margin.top,
                        margin.right,
                        margin.bottom,
                        margin.left,
                    ));
                    tasks.push(set_size(*surface, Some(width), Some(height)));
                    *old = w;
                }
                Some(_) => {}
            }
        }
        tasks.push(self.refresh());
        Task::batch(tasks)
    }

    fn refresh(&self) -> Task<Message> {
        let Some(Link(c)) = self.link.clone() else {
            return Task::none();
        };
        if self.placed.is_empty() {
            return Task::done(cosmic::Action::App(Message::Faces(vec![])));
        }
        let dark = self.core.system_theme().cosmic().is_dark;
        let offset = i64::from(chrono::Local::now().offset().local_minus_utc()) / 60;
        cosmic::task::future(async move {
            match c.widgets_faces(dark, offset).await {
                Ok(f) => Message::Faces(f),
                Err(e) => Message::Failed(e.to_string()),
            }
        })
    }

    /// Watch exactly the providers the faces need.
    fn watch(&mut self, needs: BTreeSet<String>) -> Task<Message> {
        let Some(Link(c)) = self.link.clone() else {
            return Task::none();
        };
        let on: Vec<String> = needs.difference(&self.watched).cloned().collect();
        let off: Vec<String> = self.watched.difference(&needs).cloned().collect();
        self.watched = needs;
        if on.is_empty() && off.is_empty() {
            return Task::none();
        }
        cosmic::task::future(async move {
            for p in &on {
                if let Err(e) = c.provider_watch(p, SURFACE, true).await {
                    return Message::Failed(e.to_string());
                }
            }
            for p in &off {
                let _ = c.provider_watch(p, SURFACE, false).await;
            }
            Message::Done
        })
    }
}

impl cosmic::Application for Widgets {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "io.github.gaming_rf.DockPlus.Widgets";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let w = Widgets {
            core,
            link: None,
            placed: HashMap::new(),
            faces: HashMap::new(),
            watched: BTreeSet::new(),
            live: false,
            fetched: Instant::now(),
        };
        (w, Task::none())
    }

    fn view(&self) -> Element<'_, Message> {
        cosmic::widget::space::horizontal().into()
    }

    fn view_window(&self, id: Id) -> Element<'_, Message> {
        widgets_view::view(self.face_for(id), self.fetched.elapsed().as_secs_f64())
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
        let every = if self.live { LIVE } else { IDLE };
        let mut subs = vec![
            core_link::subscription(plan).map(Message::Core),
            cosmic::iced::time::every(every).map(|_| Message::Refresh),
        ];
        if self.faces.values().any(|f| f.kind == "clock") {
            subs.push(cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Core(CoreMsg::Connected(link, _)) => {
                let c = link.0.clone();
                self.link = Some(link);
                return cosmic::task::future(async move {
                    let _ = c.surface_visible(SURFACE, true).await;
                    match c.widgets_state().await {
                        Ok(s) => Message::State(s),
                        Err(e) => Message::Failed(e.to_string()),
                    }
                });
            }
            Message::Core(CoreMsg::Event(ev)) => {
                if let Event::WidgetsState(s) = *ev {
                    return self.sync(s);
                }
            }
            Message::Core(CoreMsg::Disconnected(e)) => {
                self.link = None;
                self.watched.clear();
                eprintln!("dockplus widgets: {e}");
            }
            Message::State(s) => return self.sync(s),
            Message::Refresh => return self.refresh(),
            Message::Faces(faces) => {
                self.fetched = Instant::now();
                self.live = faces.iter().any(|f| f.live);
                let needs = faces.iter().flat_map(|f| f.needs.iter().cloned()).collect();
                self.faces = faces.into_iter().map(|f| (f.id.clone(), f)).collect();
                return self.watch(needs);
            }
            Message::Tick | Message::Done => {}
            Message::Failed(e) => eprintln!("dockplus widgets: {e}"),
        }
        Task::none()
    }
}
