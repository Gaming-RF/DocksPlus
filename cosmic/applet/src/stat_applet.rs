//! COSMIC system applet, one per Meter (overview, cpu, memory, disk, network): a fixed-width figure in the panel, details in a popup.

use std::marker::PhantomData;

use cosmic::app::{Core, Task};
use cosmic::iced::window::Id;
use cosmic::iced::{Alignment, Length, Rectangle, Subscription};
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget::{self, button, icon, text, Column, Row};
use cosmic::Element;

use crate::core_link::{self, CoreMsg, Link, Plan};
use crate::meters::{Line, Meter, Samples};

pub struct StatApplet<M: Meter> {
    core: Core,
    popup: Option<Id>,
    link: Option<Link>,
    samples: Samples,
    error: Option<String>,
    /// Watch surfaces: "cosmic-panel.<id>" for the bar, ".popup" for popup-only providers.
    surface: &'static str,
    popup_surface: &'static str,
    _meter: PhantomData<M>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Core(CoreMsg),
    PopupClosed(Id),
    /// Open the popup and watch the popup-only providers while it is open.
    Open(cosmic::surface::Action<Message>),
    Close(Id),
    Done,
    CallFailed(String),
}

impl<M: Meter> StatApplet<M> {
    fn watch_popup(&self, on: bool) -> Task<Message> {
        let (Some(Link(c)), false) = (self.link.clone(), M::POPUP_WATCH.is_empty()) else {
            return Task::none();
        };
        let surface = self.popup_surface;
        cosmic::task::future(async move {
            for p in M::POPUP_WATCH {
                if let Err(e) = c.provider_watch(p, surface, on).await {
                    return Message::CallFailed(e.to_string());
                }
            }
            Message::Done
        })
    }

    fn line(l: Line) -> Element<'static, Message> {
        match l {
            Line::Heading(t) => text::heading(t).into(),
            Line::Note(t) => text::caption(t).into(),
            Line::Pair(k, v) | Line::Proc(k, v) => Row::new()
                .spacing(8)
                .push(text::body(k).width(Length::Fill))
                .push(text::body(v).font(cosmic::font::mono()))
                .into(),
            Line::Bar(label, v) => Column::new()
                .spacing(2)
                .push(text::caption(label))
                .push(widget::determinate_linear(v / 100.0).girth(6))
                .into(),
        }
    }

    fn popup_view(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(6).padding(12);
        if self.link.is_none() {
            col = col.push(text::body("DockPlus core is not running"));
        }
        for l in M::popup(&self.samples) {
            col = col.push(Self::line(l));
        }
        if let Some(e) = &self.error {
            col = col.push(text::caption(e.clone()));
        }
        col.width(Length::Fixed(300.0)).into()
    }
}

impl<M: Meter> cosmic::Application for StatApplet<M> {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = M::APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let surface: &'static str = Box::leak(format!("cosmic-panel.{}", M::ID).into_boxed_str());
        let popup_surface: &'static str = Box::leak(format!("{surface}.popup").into_boxed_str());
        let app = StatApplet {
            core,
            popup: None,
            link: None,
            samples: Samples::default(),
            error: None,
            surface,
            popup_surface,
            _meter: PhantomData,
        };
        (app, Task::none())
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn subscription(&self) -> Subscription<Message> {
        let plan = Plan {
            timers: false,
            watch: M::WATCH,
            watch_surface: self.surface,
        };
        core_link::subscription(plan).map(Message::Core)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Core(CoreMsg::Connected(link, _)) => {
                self.link = Some(link);
                self.error = None;
                if self.popup.is_some() {
                    return self.watch_popup(true); // daemon restarted while the popup was open
                }
            }
            Message::Core(CoreMsg::Disconnected(why)) => {
                self.link = None;
                self.samples = Samples::default();
                self.error = Some(why);
            }
            Message::Core(CoreMsg::Event(ev)) => {
                self.samples.take(*ev);
            }
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                    return self.watch_popup(false);
                }
            }
            Message::Open(a) => {
                return Task::batch([
                    cosmic::task::message(cosmic::Action::Surface(a)),
                    self.watch_popup(true),
                ])
            }
            Message::Close(id) => {
                self.popup = None;
                return Task::batch([
                    cosmic::task::message(cosmic::Action::Surface(destroy_popup(id))),
                    self.watch_popup(false),
                ]);
            }
            Message::Done => {}
            Message::CallFailed(e) => self.error = Some(e),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let have_popup = self.popup;
        let content = Row::new()
            .spacing(4)
            .align_y(Alignment::Center)
            .push(icon::from_name(M::ICON).size(16))
            .push(
                self.core
                    .applet
                    .text(M::panel(&self.samples))
                    .font(cosmic::font::mono()),
            );
        let btn = button::custom(content)
            .padding([4, 8])
            .class(cosmic::theme::Button::AppletIcon)
            .on_press_with_rectangle(move |offset, bounds| {
                if let Some(id) = have_popup {
                    return Message::Close(id);
                }
                Message::Open(app_popup::<StatApplet<M>>(
                    |_| Default::default(),
                    move |state: &mut StatApplet<M>| {
                        let new_id = Id::unique();
                        state.popup = Some(new_id);
                        let mut s = state.core.applet.get_popup_settings(
                            state.core.main_window_id().unwrap(),
                            new_id,
                            None,
                            None,
                            None,
                        );
                        s.positioner.anchor_rect = Rectangle {
                            x: (bounds.x - offset.x) as i32,
                            y: (bounds.y - offset.y) as i32,
                            width: bounds.width as i32,
                            height: bounds.height as i32,
                        };
                        s
                    },
                    Some(Box::new(|state: &StatApplet<M>| {
                        Element::from(state.core.applet.popup_container(state.popup_view()))
                            .map(cosmic::Action::App)
                    })),
                ))
            });
        self.core.applet.autosize_window(btn).into()
    }

    fn view_window(&self, _id: Id) -> Element<'_, Message> {
        "".into()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}
