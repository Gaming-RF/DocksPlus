//! COSMIC Island tab views: Home, Now Playing, Timer, Clipboard, Notes. Pure drawing.

use cosmic::iced::widget::text_editor;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{button, container, icon, mouse_area, text, Column, Row};
use cosmic::Element;
use dp_client::{timer_format, Timer};

use crate::island_app::{Island, Message};
use crate::island_view::{clock, icon_name, sym};

const PRESETS_MIN: [u64; 4] = [1, 5, 10, 25];

pub fn home(s: &Island, now: i64) -> Element<'_, Message> {
    let mut side = Column::new().spacing(6);
    for a in s.activities.iter().take(4) {
        let right = match a.ends_at_ms {
            Some(end) => clock(end - now),
            None => a.detail.clone(),
        };
        side = side.push(
            Row::new()
                .spacing(8)
                .push(sym(&a.icon, 16))
                .push(text::body(a.title.clone()).width(Length::Fill))
                .push(text::body(right)),
        );
    }
    if s.activities.is_empty() {
        side = side.push(text::caption("Nothing live right now"));
    }
    let t = chrono::Local::now().format("%H:%M").to_string();
    Row::new()
        .spacing(28)
        .push(text::title1(t))
        .push(side.width(Length::Fill))
        .into()
}

pub fn now_playing(s: &Island, now: i64) -> Element<'_, Message> {
    let Some(m) = &s.media else {
        return Column::new()
            .push(text::title3("Nothing playing"))
            .push(text::caption("Start music in any player"))
            .into();
    };
    let pos = m.position_ms as i64 + if m.playing { now - m.position_at_ms } else { 0 };
    let progress = if m.length_ms > 0 {
        (pos as f32 / m.length_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ctl = |logical: &str, msg: Message, on: bool| {
        let b = button::icon(icon::from_name(icon_name(logical)).size(20));
        if on {
            b.on_press(msg)
        } else {
            b
        }
    };
    let buttons = Row::new()
        .spacing(18)
        .push(ctl("prev", Message::Media("prev"), m.can_prev))
        .push(ctl(
            if m.playing { "pause" } else { "play" },
            Message::Media("toggle"),
            true,
        ))
        .push(ctl("next", Message::Media("next"), m.can_next));
    let who = [m.artist.as_str(), m.app.as_str()]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ");
    let mut col = Column::new()
        .spacing(6)
        .push(text::title3(m.title.clone()))
        .push(text::body(who));
    if m.length_ms > 0 {
        col = col.push(cosmic::widget::determinate_linear(progress).girth(5));
    }
    col.push(container(buttons).center_x(Length::Fill)).into()
}

fn timer_row(t: &Timer, now: i64) -> Element<'_, Message> {
    let left = if t.state == "finished" {
        "Done".to_string()
    } else {
        timer_format::format(t, now)
    };
    let act = |logical: &str, a: &'static str| {
        button::icon(icon::from_name(icon_name(logical)).size(16))
            .on_press(Message::TimerAction(t.id.clone(), a))
    };
    let mut r = Row::new()
        .spacing(8)
        .align_y(Alignment::Center)
        .push(text::body(t.label.clone()).width(Length::Fill))
        .push(text::title4(left));
    match t.state.as_str() {
        "running" => r = r.push(act("pause", "pause")),
        "paused" => r = r.push(act("play", "resume")),
        _ => {}
    }
    let end = if t.state == "finished" {
        "dismiss"
    } else {
        "cancel"
    };
    r.push(
        button::icon(icon::from_name("window-close-symbolic").size(16))
            .on_press(Message::TimerAction(t.id.clone(), end)),
    )
    .into()
}

pub fn timers(s: &Island, now: i64) -> Element<'_, Message> {
    let mut list: Vec<&Timer> = s.timers.iter().collect();
    list.sort_by_key(|t| t.ends_at_ms.unwrap_or(i64::MAX));
    let mut col = Column::new().spacing(4);
    for t in list {
        col = col.push(timer_row(t, now));
    }
    if s.timers.is_empty() {
        col = col.push(text::caption("No timers. Start one:"));
    }
    let mut presets = Row::new().spacing(6);
    for min in PRESETS_MIN {
        presets =
            presets.push(button::standard(format!("{min} min")).on_press(Message::StartTimer(min)));
    }
    col.push(presets).into()
}

/// Newest copies; a click copies one again (secrets show masked and are never put back from here).
pub fn clipboard(s: &Island) -> Element<'_, Message> {
    let mut col = Column::new().spacing(2);
    for c in &s.clips {
        let first = c
            .title
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(60)
            .collect::<String>();
        let label = match (&c.secret, c.kind.as_str()) {
            (Some(kind), _) => format!("{kind} ••••••"),
            (None, "image") => format!("Image {}×{}", c.width, c.height),
            _ => first,
        };
        let row = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(text::body(label).width(Length::Fill))
            .push(text::caption(
                c.source_app.rsplit('.').next().unwrap_or("").to_string(),
            ));
        let b = button::custom(row)
            .width(Length::Fill)
            .class(cosmic::theme::Button::MenuItem);
        col = col.push(if c.secret.is_none() {
            b.on_press(Message::ClipUse(c.id.clone()))
        } else {
            b
        });
    }
    if s.clips.is_empty() {
        col = col.push(text::caption(
            "Copies show up here; click one to copy it again.",
        ));
    }
    col.into()
}

pub fn notes(s: &Island) -> Element<'_, Message> {
    // Keyboard only after a click in the text (Message::Type asks the compositor for on-demand focus).
    let editor = text_editor(&s.editor)
        .on_action(Message::Edit)
        .placeholder("Click to write…")
        .height(Length::Fill);
    mouse_area(editor).on_press(Message::Type).into()
}
