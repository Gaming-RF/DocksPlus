//! COSMIC Dock state work: core calls, surface size and anchor, dock.state and events, tile quick jobs and cards.

use cosmic::app::Task;
use cosmic::iced::platform_specific::shell::commands::layer_surface::{
    set_anchor, set_exclusive_zone, set_size, Anchor,
};
use dp_client::{DockItem, DockState, Event};

use crate::core_link::Link;
use crate::dock_app::{Dock, Message, CARD, EDGE_GAP, GAP, PAD, STRIP, SURFACE, TILE_WATCH};
use crate::dock_apps;
use crate::dock_view;

impl Dock {
    pub fn call<F, Fut, T>(&self, f: F) -> Task<Message>
    where
        F: FnOnce(dp_client::Client) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<T, dp_client::Error>> + Send + 'static,
    {
        let Some(Link(c)) = self.link.clone() else {
            return Task::none();
        };
        cosmic::task::future(async move {
            match f(c).await {
                Ok(_) => Message::Done,
                Err(e) => Message::Failed(e.to_string()),
            }
        })
    }

    pub fn fetch<T: Send + 'static>(
        &self,
        f: impl std::future::Future<Output = Result<T, dp_client::Error>> + Send + 'static,
        wrap: fn(T) -> Message,
    ) -> Task<Message> {
        cosmic::task::future(async move {
            match f.await {
                Ok(v) => wrap(v),
                Err(e) => Message::Failed(e.to_string()),
            }
        })
    }

    pub fn vertical(&self) -> bool {
        self.state
            .as_ref()
            .is_some_and(|s| s.settings.position != "bottom")
    }

    pub fn autohide(&self) -> bool {
        self.state.as_ref().is_some_and(|s| s.settings.autohide)
    }

    pub fn icon_size(&self) -> u32 {
        self.state.as_ref().map_or(48, |s| s.settings.size)
    }

    /// Items actually drawn (apps that resolve, tiles built on COSMIC, folders, separators).
    pub fn shown(&self) -> Vec<DockItem> {
        let Some(s) = &self.state else { return vec![] };
        s.items
            .iter()
            .filter(|i| match i.kind.as_str() {
                "app" => self.apps.contains_key(&i.id),
                "widget" => dock_view::TILES.contains(&i.id.as_str()),
                _ => true,
            })
            .cloned()
            .collect()
    }

    /// Bar thickness and length, plus the card when open; the surface is exactly this big.
    pub fn layout(&self) -> (u32, u32, u32) {
        let n = self.shown().len() as u32;
        let size = self.icon_size();
        let thick = size + 2 * PAD + 4;
        let long = n.max(1) * (size + GAP) + 2 * PAD;
        if self.hidden {
            return if self.vertical() {
                (STRIP, long, thick)
            } else {
                (long, STRIP, thick)
            };
        }
        // The gap off the edge is inside the surface (padding), so the shown dock touches the edge too: the pointer
        // pushed against the edge stays on it, instead of hiding it and finding the strip again.
        let thick = thick + EDGE_GAP;
        let (w, h) = if self.vertical() {
            (thick, long)
        } else {
            (long, thick)
        };
        match (&self.card, self.vertical()) {
            (None, _) => (w, h, thick),
            (Some(_), false) => (w.max(CARD.0), h + CARD.1, thick),
            (Some(_), true) => (w + CARD.0, h.max(CARD.1), thick),
        }
    }

    pub fn resize(&self) -> Task<Message> {
        self.settle.resized();
        let (w, h, thick) = self.layout();
        let Some(s) = &self.state else {
            return Task::none();
        };
        let anchor = match s.settings.position.as_str() {
            "left" => Anchor::LEFT,
            "right" => Anchor::RIGHT,
            _ => Anchor::BOTTOM,
        };
        let zone = if s.settings.autohide { 0 } else { thick as i32 };
        set_anchor(self.surface, anchor)
            .chain(set_size(self.surface, Some(w), Some(h)))
            .chain(set_exclusive_zone(self.surface, zone))
    }

    pub fn on_state(&mut self, s: DockState) -> Task<Message> {
        if !s.apps_seeded {
            // First run on COSMIC: COSMIC's own dock favourites become the pinned apps.
            let mut items: Vec<DockItem> = dock_apps::cosmic_favourites()
                .into_iter()
                .map(|id| DockItem {
                    kind: "app".into(),
                    id,
                })
                .collect();
            items.extend(s.items);
            return self.call(move |c| async move { c.dock_set_items(items).await });
        }
        let ids: Vec<String> = s
            .items
            .iter()
            .filter(|i| i.kind == "app")
            .map(|i| i.id.clone())
            .collect();
        let watch: Vec<&'static str> = TILE_WATCH
            .iter()
            .filter(|(tile, _)| s.items.iter().any(|i| i.kind == "widget" && i.id == *tile))
            .map(|(_, p)| *p)
            .collect();
        if !s.settings.autohide {
            self.hidden = false;
        }
        self.state = Some(s);
        let apps = cosmic::task::future(async move { Message::Apps(dock_apps::resolve(&ids)) });
        let w = self.call(move |c| async move {
            for p in watch {
                c.provider_watch(p, SURFACE, true).await?;
            }
            Ok(())
        });
        Task::batch([apps, w, self.resize()])
    }

    pub fn on_event(&mut self, ev: Event) -> Task<Message> {
        match ev {
            Event::DockState(s) => return self.on_state(s),
            Event::TimerChanged(t) | Event::TimerFinished(t) => {
                self.timers.retain(|x| x.id != t.id);
                self.timers.push(t);
            }
            Event::TimerRemoved(p) => self.timers.retain(|x| x.id != p.id),
            Event::MediaChanged(p) => self.media = p.now,
            Event::ProviderBattery(b) => self.sample("battery", &b),
            Event::ProviderCpu(x) => self.sample("cpu", &x),
            Event::ProviderDisk(x) => self.sample("disk", &x),
            Event::ProviderNet(x) => self.sample("net", &x),
            _ => {}
        }
        Task::none()
    }

    fn sample<T: serde::Serialize>(&mut self, id: &'static str, v: &T) {
        if let Ok(v) = serde_json::to_value(v) {
            self.samples.insert(id, v);
        }
    }

    /// Click: launch / toggle / pause-resume; folders and the rest open their card.
    pub fn quick(&mut self, item: DockItem) -> Task<Message> {
        match (item.kind.as_str(), item.id.as_str()) {
            ("widget", "now_playing") if self.media.is_some() => {
                self.update_inner(Message::MediaCtl("toggle"))
            }
            ("widget", "timer") => {
                let t = dp_client::timer_format::soonest(&self.timers).cloned();
                match t {
                    Some(t) if t.state == "running" => {
                        self.call(move |c| async move { c.timer_pause(&t.id).await })
                    }
                    Some(t) if t.state == "paused" => {
                        self.call(move |c| async move { c.timer_resume(&t.id).await })
                    }
                    _ => self.update_inner(Message::StartTimer(5)),
                }
            }
            _ => self.open_card(item),
        }
    }

    pub fn open_card(&mut self, item: DockItem) -> Task<Message> {
        let key = format!("{}:{}", item.kind, item.id);
        if self.card.as_deref() == Some(&key) {
            self.card = None;
            return self.resize();
        }
        self.card = Some(key);
        let files = if item.kind == "folder" {
            let Some(Link(c)) = self.link.clone() else {
                return self.resize();
            };
            self.fetch(
                async move { c.folder_recent(&item.id, "", 40).await },
                Message::Files,
            )
        } else {
            Task::none()
        };
        Task::batch([files, self.resize()])
    }

    fn update_inner(&mut self, message: Message) -> Task<Message> {
        <Self as cosmic::Application>::update(self, message)
    }
}
