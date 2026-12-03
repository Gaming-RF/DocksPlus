//! COSMIC Island keyboard. The surface is on-demand only while the panel shows Notes, so hovering never takes the
//! keyboard and the compositor focuses it on a click in the panel. Focus there means typing (the panel stays open);
//! focus going elsewhere or Esc ends it, and the panel closes if the pointer has left. Also resize (pill <-> panel).

use cosmic::app::Task;
use cosmic::iced::keyboard::{self, key::Named, Key};
use cosmic::iced::platform_specific::shell::commands::layer_surface::{
    set_keyboard_interactivity, set_size, KeyboardInteractivity,
};
use cosmic::iced::{event, window, Event, Subscription};

use crate::island_app::{Island, Message, COMPACT, EXPANDED, LEAVE};
use crate::island_tasks::after;

/// Keyboard focus came (true) or went (false); Esc counts as going.
pub fn subscription() -> Subscription<Message> {
    event::listen_with(|e, _status, _window| match e {
        Event::Window(window::Event::Focused) => Some(Message::KeyFocus(true)),
        Event::Window(window::Event::Unfocused) => Some(Message::KeyFocus(false)),
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        }) => Some(Message::KeyFocus(false)),
        _ => None,
    })
}

impl Island {
    /// On-demand while the panel shows Notes, none otherwise. Layer-shell state applies on the next commit, so a
    /// same-size resize follows each change.
    pub fn keyboard_mode(&mut self) -> Task<Message> {
        let want = self.expanded && self.tab == "notes";
        if want == self.kb_on_demand {
            return Task::none();
        }
        self.kb_on_demand = want;
        if !want {
            self.typing = false;
        }
        let mode = if want {
            KeyboardInteractivity::OnDemand
        } else {
            KeyboardInteractivity::None
        };
        let (w, h) = if self.expanded { EXPANDED } else { COMPACT };
        set_keyboard_interactivity(self.surface, mode).chain(set_size(
            self.surface,
            Some(w),
            Some(h),
        ))
    }

    pub fn on_key_focus(&mut self, focused: bool) -> Task<Message> {
        if focused {
            self.typing = true;
            return Task::none();
        }
        if !self.typing {
            return Task::none();
        }
        self.typing = false;
        // Esc while focused: give the keyboard back now (none, then on-demand again for a later click).
        let (w, h) = EXPANDED;
        let release = set_keyboard_interactivity(self.surface, KeyboardInteractivity::None)
            .chain(set_keyboard_interactivity(
                self.surface,
                KeyboardInteractivity::OnDemand,
            ))
            .chain(set_size(self.surface, Some(w), Some(h)));
        release.chain(self.leave_if_gone())
    }

    /// Close after the usual grace period unless the pointer is back (a leave that waited for typing to end).
    fn leave_if_gone(&mut self) -> Task<Message> {
        if self.hovered || !self.expanded {
            return Task::none();
        }
        self.hover_gen += 1;
        after(LEAVE, Message::Leave(self.hover_gen))
    }

    pub fn resize(&mut self, expanded: bool) -> Task<Message> {
        self.expanded = expanded;
        self.settle.resized();
        let (w, h) = if expanded { EXPANDED } else { COMPACT };
        set_size(self.surface, Some(w), Some(h)).chain(self.keyboard_mode())
    }
}
