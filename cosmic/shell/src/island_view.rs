//! COSMIC Island views: the black pill (first two live activities) and the expanded panel with its tabs. Pure drawing.

use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{button, container, icon, mouse_area, space, text, Column, Row};
use cosmic::Element;
use dp_client::timer_format;
use dp_client::Activity;

use crate::island_app::{Island, Message};
use crate::island_tabs;

const ICONS: &str = include_str!("../../../catalog/icons.toml");
const TABS: &str = include_str!("../../../catalog/island-tabs.toml");

/// Logical icon (catalog/icons.toml) -> freedesktop name (the `gnome` column; COSMIC uses the same theme names).
pub fn icon_name(logical: &str) -> String {
    ICONS
        .lines()
        .find(|l| l.split_whitespace().next() == Some(logical))
        .and_then(|l| l.split("gnome = \"").nth(1))
        .and_then(|r| r.split('"').next())
        .unwrap_or("emblem-default-symbolic")
        .to_string()
}

/// Display name of a tab from the catalog.
fn tab_name(id: &str) -> String {
    let key = format!("id = \"{id}\"");
    TABS.lines()
        .find(|l| l.contains(&key))
        .and_then(|l| l.split("name = \"").nth(1))
        .and_then(|r| r.split('"').next())
        .unwrap_or(id)
        .to_string()
}

fn black<'a>(
    content: impl Into<Element<'a, Message>>,
    radius: f32,
) -> container::Container<'a, Message, cosmic::Theme> {
    container(content).class(cosmic::theme::Container::custom(move |_| {
        container::Style {
            background: Some(Color::BLACK.into()),
            text_color: Some(Color::WHITE),
            icon_color: Some(Color::WHITE),
            border: Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }))
}

pub fn sym(logical: &str, size: u16) -> Element<'static, Message> {
    icon::from_name(icon_name(logical)).size(size).into()
}

pub fn clock(ms: i64) -> String {
    let s = (ms.max(0) + 999) / 1000;
    let (h, m, ss) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{ss:02}")
    } else {
        format!("{m}:{ss:02}")
    }
}

fn short(a: &Activity, now: i64) -> String {
    match (a.kind.as_str(), a.ends_at_ms, a.percent) {
        ("timer", Some(end), _) => clock(end - now),
        ("charging", _, Some(p)) => format!("{p:.0}%"),
        ("timer", None, _) => a.detail.clone(),
        _ => a.title.chars().take(18).collect(),
    }
}

fn slot(a: Option<&Activity>, now: i64) -> Element<'_, Message> {
    match a {
        Some(a) => Row::new()
            .spacing(6)
            .align_y(Alignment::Center)
            .push(sym(&a.icon, 14))
            .push(text::body(short(a, now)))
            .into(),
        None => space::horizontal().width(Length::Shrink).into(),
    }
}

pub fn view(s: &Island) -> Element<'_, Message> {
    let now = timer_format::now_ms();
    let body: Element<_> = if s.expanded {
        panel(s, now)
    } else {
        compact(s, now)
    };
    let area = mouse_area(body)
        .on_enter(Message::Enter)
        .on_exit(Message::Exit);
    // Clicking the pill opens; inside the panel, clicks go to its widgets.
    let area = if s.expanded {
        area
    } else {
        area.on_press(Message::Toggle)
    };
    container(area)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .into()
}

fn compact(s: &Island, now: i64) -> Element<'_, Message> {
    // A little sign briefly takes the pill's place.
    if let Some((icon, label)) = &s.sign {
        let row = Row::new()
            .padding([0, 14])
            .spacing(8)
            .align_y(Alignment::Center)
            .push(sym(icon, 14))
            .push(text::body(label.clone()));
        return black(row, 17.0)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .into();
    }
    let row = Row::new()
        .padding([0, 14])
        .align_y(Alignment::Center)
        .push(slot(s.activities.first(), now))
        .push(space::horizontal())
        .push(slot(s.activities.get(1), now));
    let width = if s.activities.is_empty() {
        Length::Fixed(90.0)
    } else {
        Length::Fill
    };
    black(row, 17.0)
        .width(width)
        .height(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn panel(s: &Island, now: i64) -> Element<'_, Message> {
    let mut tabs = Row::new().spacing(4).align_y(Alignment::Center);
    for t in &s.tabs {
        let logical = match t.as_str() {
            "now_playing" => "music",
            "notes" => "note",
            other => other,
        };
        let b = button::icon(icon::from_name(icon_name(logical)).size(16))
            .selected(*t == s.tab)
            .on_press(Message::Tab(t.clone()));
        tabs = tabs.push(b);
    }
    tabs = tabs
        .push(space::horizontal())
        .push(text::caption(tab_name(&s.tab)));
    let body = match s.tab.as_str() {
        "now_playing" => island_tabs::now_playing(s, now),
        "timer" => island_tabs::timers(s, now),
        "notes" => island_tabs::notes(s),
        "clipboard" => island_tabs::clipboard(s),
        _ => island_tabs::home(s, now),
    };
    let mut col = Column::new()
        .spacing(10)
        .push(tabs)
        .push(container(body).height(Length::Fill));
    if s.link.is_none() {
        col = col.push(text::caption("DockPlus core is not running"));
    } else if let Some(e) = &s.error {
        col = col.push(text::caption(e.clone()));
    }
    black(col.padding([12, 16]), 26.0)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_lookups() {
        assert_eq!(icon_name("timer"), "alarm-symbolic");
        assert_eq!(icon_name("nope"), "emblem-default-symbolic");
        assert_eq!(tab_name("now_playing"), "Now Playing");
        assert_eq!(clock(65_000), "1:05");
        assert_eq!(clock(3_725_000), "1:02:05");
    }
}
