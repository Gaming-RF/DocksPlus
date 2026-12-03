//! COSMIC Island state work: core calls, the (re)connect load, core events, debounced note saving.

use std::time::Duration;

use cosmic::app::Task;
use cosmic::iced::widget::text_editor;
use dp_client::{Activity, ClipItem, Event, Note, NowPlaying, Timer};

/// Copies the Clipboard tab lists.
pub const CLIPS: usize = 8;

use crate::core_link::Link;
use crate::island_app::{Island, Message, BUILT, SAVE};

/// What a (re)connect fetches.
#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub tabs: Vec<String>,
    pub activities: Vec<Activity>,
    pub media: Option<NowPlaying>,
    pub timers: Vec<Timer>,
    pub note: Option<Note>,
    pub clips: Vec<ClipItem>,
    pub signs: Vec<String>,
}

pub fn after(d: Duration, m: Message) -> Task<Message> {
    cosmic::task::future(async move {
        tokio::time::sleep(d).await;
        m
    })
}

impl Island {
    /// Run one core call in the background; errors show in the panel.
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

    pub fn load(c: dp_client::Client) -> Task<Message> {
        cosmic::task::future(async move {
            let l = async {
                Ok::<_, dp_client::Error>(Loaded {
                    tabs: c.island_state().await?.tabs,
                    signs: c.island_state().await?.signs,
                    activities: c.island_activities().await?,
                    media: c.media_now().await?,
                    timers: c.timer_list().await?,
                    note: c.note_list().await?.into_iter().next(),
                    clips: c.clipboard_list("", "all", CLIPS as u32).await?,
                })
            };
            match l.await {
                Ok(l) => Message::Loaded(Box::new(l)),
                Err(e) => Message::Failed(e.to_string()),
            }
        })
    }

    pub fn save_note(&mut self) -> Task<Message> {
        let body = self.editor.text();
        match (self.note.clone(), &self.link) {
            (Some(n), _) => self.call(move |c| async move { c.note_update(&n.id, &body).await }),
            // First text with no note: make one, once; later saves update it.
            (None, Some(Link(c))) if !self.creating => {
                self.creating = true;
                let c = c.clone();
                cosmic::task::future(async move {
                    match c.note_create(&body).await {
                        Ok(n) => Message::Created(n),
                        Err(e) => Message::Failed(e.to_string()),
                    }
                })
            }
            (None, _) => after(SAVE, Message::Save(self.edit_gen)),
        }
    }

    pub fn on_event(&mut self, ev: Event) {
        match ev {
            Event::IslandActivities(p) => self.activities = p.activities,
            Event::MediaChanged(p) => self.media = p.now,
            Event::IslandState(s) => {
                self.signs_on = s.signs;
                self.set_tabs(s.tabs);
            }
            Event::TimerChanged(t) | Event::TimerFinished(t) => {
                self.timers.retain(|x| x.id != t.id);
                self.timers.push(t);
            }
            Event::TimerRemoved(p) => self.timers.retain(|x| x.id != p.id),
            Event::ClipboardAdded(i) | Event::ClipboardChanged(i) => {
                self.clips.retain(|x| x.id != i.id);
                self.clips.insert(0, i);
                self.clips.truncate(CLIPS);
            }
            Event::ClipboardRemoved(p) => self.clips.retain(|x| x.id != p.id),
            Event::ClipboardCleared(_) => self.clips.retain(|x| x.pinboard.is_some()),
            Event::NoteChanged(n)
                if self.note.as_ref().is_none_or(|o| o.id == n.id) && !self.typing =>
            {
                self.editor = text_editor::Content::with_text(&n.body);
                self.note = Some(n);
            }
            _ => {}
        }
    }

    pub fn set_tabs(&mut self, tabs: Vec<String>) {
        let shown: Vec<String> = BUILT
            .iter()
            .filter(|b| tabs.iter().any(|t| t == *b))
            .map(|s| s.to_string())
            .collect();
        self.tabs = if shown.is_empty() {
            vec!["home".into()]
        } else {
            shown
        };
        if !self.tabs.contains(&self.tab) {
            self.tab = self.tabs[0].clone();
        }
    }
}
