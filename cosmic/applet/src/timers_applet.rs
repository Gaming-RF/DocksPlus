//! COSMIC Timers applet: soonest countdown in the panel; popup with each timer's controls and presets.

use std::time::Duration;

use cosmic::app::{Core, Task};
use cosmic::iced::window::Id;
use cosmic::iced::{Alignment, Length, Rectangle, Subscription};
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget::{self, button, icon, text, Column, Row};
use cosmic::Element;
use dp_client::{timer_format, Event, Timer};

use crate::core_link::{self, CoreMsg, Link, Plan, SURFACE};

const APP_ID: &str = "io.github.gaming_rf.DockPlus.Timers";
const PRESETS_MIN: [u64; 3] = [1, 5, 25];

#[derive(Default)]
pub struct TimersApplet {
    core: Core,
    popup: Option<Id>,
    link: Option<Link>,
    timers: Vec<Timer>,
    error: Option<String>,
    now: i64,
}

#[derive(Debug, Clone)]
pub enum Message {
    Core(CoreMsg),
    Tick,
    PopupClosed(Id),
    Surface(cosmic::surface::Action<Message>),
    Start(u64),
    Pause(String),
    Resume(String),
    Cancel(String),
    Dismiss(String),
    CallFailed(String),
}

impl TimersApplet {
    fn upsert(&mut self, t: Timer) {
        match self.timers.iter_mut().find(|x| x.id == t.id) {
            Some(slot) => *slot = t,
            None => self.timers.push(t),
        }
    }

    /// Runs one core call off the UI thread; only failures come back as messages.
    fn call<F, Fut, T>(&self, f: F) -> Task<Message>
    where
        F: FnOnce(dp_client::Client) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<T, dp_client::Error>> + Send + 'static,
        T: Send + 'static,
    {
        let Some(Link(client)) = self.link.clone() else {
            return Task::none();
        };
        cosmic::task::future(async move {
            match f(client).await {
                Ok(_) => Message::Tick,
                Err(e) => Message::CallFailed(e.to_string()),
            }
        })
    }

    fn panel_label(&self) -> Option<String> {
        timer_format::soonest(&self.timers).map(|t| timer_format::format(t, self.now))
    }

    fn timer_row(&self, t: &Timer) -> Element<'_, Message> {
        let id = t.id.clone();
        let left = match t.state.as_str() {
            "finished" => "done".to_string(),
            "paused" => format!("{} (paused)", timer_format::format(t, self.now)),
            _ => timer_format::format(t, self.now),
        };
        let (icon_name, msg) = match t.state.as_str() {
            "running" => ("media-playback-pause-symbolic", Message::Pause(id.clone())),
            "paused" => ("media-playback-start-symbolic", Message::Resume(id.clone())),
            _ => ("object-select-symbolic", Message::Dismiss(id.clone())),
        };
        let mut r = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(text::body(t.label.clone()).width(Length::Fill))
            .push(text::body(left).font(cosmic::font::mono()))
            .push(button::icon(icon::from_name(icon_name)).on_press(msg));
        if t.state != "finished" {
            r = r.push(
                button::icon(icon::from_name("window-close-symbolic"))
                    .on_press(Message::Cancel(id)),
            );
        }
        r.into()
    }

    fn popup_view(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(8).padding(12);
        if self.link.is_none() {
            col = col.push(text::body("DockPlus core is not running"));
        }
        for t in &self.timers {
            col = col.push(self.timer_row(t));
        }
        if !self.timers.is_empty() {
            col = col.push(widget::divider::horizontal::default());
        }
        let presets = PRESETS_MIN.iter().fold(Row::new().spacing(8), |r, m| {
            r.push(button::standard(format!("{m} min")).on_press(Message::Start(*m)))
        });
        col = col.push(presets);
        if let Some(e) = &self.error {
            col = col.push(text::caption(e.clone()));
        }
        col.width(Length::Fixed(300.0)).into()
    }
}

impl cosmic::Application for TimersApplet {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let app = TimersApplet {
            core,
            now: timer_format::now_ms(),
            ..Default::default()
        };
        (app, Task::none())
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn subscription(&self) -> Subscription<Message> {
        let plan = Plan {
            timers: true,
            watch: &[],
            watch_surface: SURFACE,
        };
        let mut subs = vec![core_link::subscription(plan).map(Message::Core)];
        // Tick once a second only while something is counting.
        if self.timers.iter().any(|t| t.state == "running") {
            subs.push(cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        self.now = timer_format::now_ms();
        match message {
            Message::Core(CoreMsg::Connected(link, list)) => {
                self.link = Some(link);
                self.timers = list;
                self.error = None;
            }
            Message::Core(CoreMsg::Disconnected(why)) => {
                self.link = None;
                self.timers.clear();
                self.error = Some(why);
            }
            Message::Core(CoreMsg::Event(ev)) => match *ev {
                Event::TimerChanged(t) => self.upsert(t),
                Event::TimerRemoved(p) => self.timers.retain(|t| t.id != p.id),
                Event::TimerFinished(t) => {
                    // Only the ring owner makes noise; the panel shows "0:00" either way.
                    if t.ring_owner.as_deref() == Some(SURFACE) {
                        ring(&t);
                    }
                    self.upsert(t);
                }
                _ => {}
            },
            Message::Tick => {}
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
            }
            Message::Surface(a) => return cosmic::task::message(cosmic::Action::Surface(a)),
            Message::Start(min) => {
                return self.call(move |c| async move {
                    c.timer_start(&format!("{min} min"), min * 60_000, SURFACE)
                        .await
                })
            }
            Message::Pause(id) => {
                return self.call(move |c| async move { c.timer_pause(&id).await })
            }
            Message::Resume(id) => {
                return self.call(move |c| async move { c.timer_resume(&id).await })
            }
            Message::Cancel(id) => {
                return self.call(move |c| async move { c.timer_cancel(&id).await })
            }
            Message::Dismiss(id) => {
                return self.call(move |c| async move { c.timer_dismiss(&id).await })
            }
            Message::CallFailed(e) => self.error = Some(e),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let have_popup = self.popup;
        let content: Element<'_, Message> = match self.panel_label() {
            Some(label) => Row::new()
                .spacing(4)
                .align_y(Alignment::Center)
                .push(icon::from_name("alarm-symbolic").size(16))
                .push(self.core.applet.text(label).font(cosmic::font::mono()))
                .into(),
            None => icon::from_name("alarm-symbolic").size(16).into(),
        };
        let btn = button::custom(content)
            .padding([4, 8])
            .class(cosmic::theme::Button::AppletIcon)
            .on_press_with_rectangle(move |offset, bounds| {
                if let Some(id) = have_popup {
                    return Message::Surface(destroy_popup(id));
                }
                Message::Surface(app_popup::<TimersApplet>(
                    |_| Default::default(),
                    move |state: &mut TimersApplet| {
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
                    Some(Box::new(|state: &TimersApplet| {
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

/// The one alert for a finished timer owned by this applet. Uses the freedesktop sound theme via canberra-gtk-play if present.
fn ring(t: &Timer) {
    let _ = std::process::Command::new("canberra-gtk-play")
        .args([
            "-i",
            "complete",
            "-d",
            &format!("DockPlus timer: {}", t.label),
        ])
        .spawn();
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "DockPlus", "Timer finished", &t.label])
        .spawn();
}
