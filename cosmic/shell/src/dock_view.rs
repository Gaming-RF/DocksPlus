//! COSMIC Dock views: the glass bar (apps, separators, folders, tile faces) and the card above it. Pure drawing.

use cosmic::desktop::IconSourceExt;
use cosmic::iced::{Alignment, Border, Color, Length, Padding};
use cosmic::widget::{button, container, icon, mouse_area, space, text, Column, Row};
use cosmic::Element;
use dp_client::{timer_format, DockItem};

use crate::dock_app::{Dock, Message, CARD, EDGE_GAP, GAP, PAD};
use crate::dock_cards;
use crate::island_view::icon_name;

/// Tiles built on COSMIC so far (catalog/widgets.toml ids).
pub const TILES: &[&str] = &[
    "clock",
    "timer",
    "now_playing",
    "battery",
    "activity",
    "storage",
    "network",
];

fn glass<'a>(
    content: impl Into<Element<'a, Message>>,
    radius: f32,
) -> container::Container<'a, Message, cosmic::Theme> {
    container(content).class(cosmic::theme::Container::custom(move |_| {
        container::Style {
            background: Some(Color::from_rgba(0.12, 0.12, 0.14, 0.88).into()),
            text_color: Some(Color::WHITE),
            icon_color: Some(Color::WHITE),
            border: Border {
                radius: radius.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
            },
            ..Default::default()
        }
    }))
}

pub fn num(d: &Dock, provider: &str, path: &[&str]) -> Option<f64> {
    let mut v = d.samples.get(provider)?;
    for p in path {
        v = if let Ok(i) = p.parse::<usize>() {
            v.get(i)?
        } else {
            v.get(*p)?
        };
    }
    v.as_f64()
}

pub fn gb(b: f64) -> String {
    if b >= 1e9 {
        format!("{:.0}G", b / 1e9)
    } else {
        format!("{:.0}M", b / 1e6)
    }
}

pub fn rate(bps: f64) -> String {
    if bps >= 1e6 {
        format!("{:.1}M/s", bps / 1e6)
    } else {
        format!("{:.0}k/s", bps / 1e3)
    }
}

/// The small text under a tile's icon.
pub fn face_text(d: &Dock, id: &str) -> String {
    let now = timer_format::now_ms();
    match id {
        "clock" => chrono::Local::now().format("%H:%M").to_string(),
        "timer" => timer_format::soonest(&d.timers)
            .map(|t| timer_format::format(t, now))
            .unwrap_or_default(),
        "now_playing" => d
            .media
            .as_ref()
            .map(|m| m.title.chars().take(8).collect())
            .unwrap_or_default(),
        "battery" => match d.samples.get("battery") {
            Some(b) if b["present"] == true => {
                format!("{:.0}%", b["percent"].as_f64().unwrap_or(0.0))
            }
            Some(_) => "AC".into(),
            None => String::new(),
        },
        "activity" => num(d, "cpu", &["usage"])
            .map(|u| format!("{u:.0}%"))
            .unwrap_or_default(),
        "storage" => num(d, "disk", &["volumes", "0", "free_bytes"])
            .map(gb)
            .unwrap_or_default(),
        "network" => num(d, "net", &["rx_bps"]).map(rate).unwrap_or_default(),
        _ => String::new(),
    }
}

fn tile_icon(id: &str) -> &'static str {
    match id {
        "clock" => "calendar",
        "timer" => "timer",
        "now_playing" => "music",
        "battery" => "battery",
        "activity" => "cpu",
        "storage" => "disk",
        _ => "net_speed",
    }
}

fn item<'a>(d: &'a Dock, it: &DockItem, size: u16) -> Element<'a, Message> {
    let hold = |content: Element<'a, Message>| -> Element<'a, Message> {
        let it = it.clone();
        mouse_area(content)
            .on_press(Message::Press(it.clone()))
            .on_release(Message::Release(it))
            .into()
    };
    match it.kind.as_str() {
        "app" => match d.apps.get(&it.id) {
            Some(a) => {
                let b = button::custom(icon(a.data.icon.as_cosmic_icon()).size(size))
                    .padding(2)
                    .class(cosmic::theme::Button::Icon)
                    .on_press(Message::Launch(it.id.clone()));
                let show = d.state.as_ref().is_some_and(|s| s.settings.indicators);
                // Up to three dots, one per open window; the row keeps its height when there are none.
                let n = if show {
                    d.running.count(&it.id).min(3)
                } else {
                    0
                };
                let dots = Row::with_children((0..n).map(|_| dot()))
                    .spacing(3)
                    .height(Length::Fixed(4.0));
                Column::new()
                    .align_x(Alignment::Center)
                    .spacing(1)
                    .push(b)
                    .push(dots)
                    .into()
            }
            None => space::horizontal().width(Length::Shrink).into(),
        },
        "separator" => {
            let (w, h) = if d.vertical() {
                (Length::Fixed(size as f32), Length::Fixed(1.0))
            } else {
                (Length::Fixed(1.0), Length::Fixed(size as f32))
            };
            container(space::horizontal())
                .width(w)
                .height(h)
                .class(cosmic::theme::Container::custom(|_| container::Style {
                    background: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.2).into()),
                    ..Default::default()
                }))
                .into()
        }
        // A folder stack is a tile like the others (its icon only: a name would widen it).
        "folder" => {
            let name = std::path::Path::new(&it.id).file_name();
            let glyph = if name.is_some_and(|n| n.eq_ignore_ascii_case("downloads")) {
                "folder-download-symbolic"
            } else {
                "folder-symbolic"
            };
            hold(tile(glyph, String::new(), size))
        }
        _ => hold(tile(
            &icon_name(tile_icon(&it.id)),
            face_text(d, &it.id),
            size,
        )),
    }
}

/// A square tile: a small icon over a caption.
fn tile<'a>(glyph: &str, caption: String, size: u16) -> Element<'a, Message> {
    let face = Column::new()
        .align_x(Alignment::Center)
        .spacing(1)
        .push(icon::from_name(glyph.to_string()).size(size / 2))
        .push(text::caption(caption));
    container(face)
        .width(Length::Fixed(size as f32))
        .height(Length::Fixed(size as f32))
        .center(Length::Fill)
        .class(cosmic::theme::Container::custom(|_| container::Style {
            background: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.08).into()),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            text_color: Some(Color::WHITE),
            icon_color: Some(Color::WHITE),
            ..Default::default()
        }))
        .into()
}

pub fn view(d: &Dock) -> Element<'_, Message> {
    // Auto-hidden: just the edge strip; touching it brings the dock back.
    if d.hidden {
        return mouse_area(space::horizontal().width(Length::Fill).height(Length::Fill))
            .on_enter(Message::Enter)
            .into();
    }
    let g = EDGE_GAP as f32;
    let pad = match d
        .state
        .as_ref()
        .map_or("bottom", |s| s.settings.position.as_str())
    {
        "left" => Padding::ZERO.left(g),
        "right" => Padding::ZERO.right(g),
        _ => Padding::ZERO.bottom(g),
    };
    mouse_area(container(bar_and_card(d)).padding(pad))
        .on_enter(Message::Enter)
        .on_exit(Message::Leave)
        .into()
}

fn dot<'a>() -> Element<'a, Message> {
    container(space::horizontal())
        .width(Length::Fixed(4.0))
        .height(Length::Fixed(4.0))
        .class(cosmic::theme::Container::custom(|_| container::Style {
            background: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.85).into()),
            border: Border {
                radius: 2.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }))
        .into()
}

fn bar_and_card(d: &Dock) -> Element<'_, Message> {
    let size = d.state.as_ref().map_or(48, |s| s.settings.size) as u16;
    let items: Vec<Element<_>> = d.shown().iter().map(|it| item(d, it, size)).collect();
    let bar: Element<_> = if d.vertical() {
        glass(
            Column::with_children(items)
                .spacing(GAP as u16)
                .align_x(Alignment::Center)
                .padding(PAD as u16),
            20.0,
        )
        .into()
    } else {
        glass(
            Row::with_children(items)
                .spacing(GAP as u16)
                .align_y(Alignment::Center)
                .padding(PAD as u16),
            20.0,
        )
        .into()
    };
    let Some(card) = &d.card else {
        return container(bar).center(Length::Fill).into();
    };
    let card = glass(dock_cards::card_view(d, card).padding(14), 20.0)
        .width(Length::Fixed(CARD.0 as f32 - 8.0))
        .height(Length::Fixed(CARD.1 as f32 - 10.0));
    let body: Element<_> = match d.state.as_ref().map(|s| s.settings.position.as_str()) {
        Some("left") => Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(bar)
            .push(card)
            .into(),
        Some("right") => Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(card)
            .push(bar)
            .into(),
        _ => Column::new()
            .spacing(8)
            .align_x(Alignment::Center)
            .push(card)
            .push(bar)
            .into(),
    };
    container(body).center(Length::Fill).into()
}
