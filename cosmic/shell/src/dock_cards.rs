//! COSMIC Dock cards: what a tile or folder shows when held (timers, now playing, clock, files, figures). Pure drawing.

use cosmic::iced::{Alignment, Length};
use cosmic::widget::{button, icon, scrollable, text, Column, Row};
use dp_client::timer_format;

use crate::dock_app::{Dock, Message};
use crate::dock_view::{face_text, gb, num, rate};
use crate::island_view::icon_name;

const PRESETS_MIN: [u64; 4] = [1, 5, 10, 25];

pub fn card_view<'a>(d: &'a Dock, key: &str) -> Column<'a, Message, cosmic::Theme> {
    let (kind, id) = key.split_once(':').unwrap_or(("", ""));
    let now = timer_format::now_ms();
    let head = Row::new()
        .align_y(Alignment::Center)
        .push(
            text::heading(if kind == "folder" {
                "Downloads".to_string()
            } else {
                id.replace('_', " ")
            })
            .width(Length::Fill),
        )
        .push(
            button::icon(icon::from_name("window-close-symbolic").size(16))
                .on_press(Message::CloseCard),
        );
    let mut col = Column::new().spacing(8).push(head);
    if kind == "folder" {
        let mut list = Column::new().spacing(2);
        for f in &d.files {
            let meta = if f.partial {
                "downloading…".to_string()
            } else {
                format!("{:.1} MB", f.bytes as f64 / 1e6)
            };
            let row = Row::new()
                .spacing(8)
                .push(text::body(f.name.clone()).width(Length::Fill))
                .push(text::caption(meta));
            list = list.push(
                button::custom(row)
                    .class(cosmic::theme::Button::MenuItem)
                    .width(Length::Fill)
                    .on_press(Message::Launch(format!("file:{}", f.path))),
            );
        }
        return col.push(scrollable(list).height(Length::Fill));
    }
    match id {
        "timer" => {
            for t in &d.timers {
                col = col.push(
                    Row::new()
                        .push(text::body(t.label.clone()).width(Length::Fill))
                        .push(text::title4(timer_format::format(t, now))),
                );
            }
            let mut presets = Row::new().spacing(6);
            for m in PRESETS_MIN {
                presets = presets
                    .push(button::standard(format!("{m} min")).on_press(Message::StartTimer(m)));
            }
            col.push(presets)
        }
        "now_playing" => match &d.media {
            Some(m) => col
                .push(text::title3(m.title.clone()))
                .push(text::body(m.artist.clone()))
                .push(
                    Row::new()
                        .spacing(16)
                        .push(
                            button::icon(icon::from_name(icon_name("prev")).size(20))
                                .on_press(Message::MediaCtl("prev")),
                        )
                        .push(
                            button::icon(
                                icon::from_name(icon_name(if m.playing {
                                    "pause"
                                } else {
                                    "play"
                                }))
                                .size(20),
                            )
                            .on_press(Message::MediaCtl("toggle")),
                        )
                        .push(
                            button::icon(icon::from_name(icon_name("next")).size(20))
                                .on_press(Message::MediaCtl("next")),
                        ),
                ),
            None => col.push(text::body("Nothing playing")),
        },
        "clock" => col
            .push(text::title1(
                chrono::Local::now().format("%H:%M").to_string(),
            ))
            .push(text::body(
                chrono::Local::now().format("%A %-d %B").to_string(),
            )),
        other => col
            .push(text::title3(face_text(d, other)))
            .push(text::caption(detail(d, other))),
    }
}

fn detail(d: &Dock, id: &str) -> String {
    match id {
        "battery" => d
            .samples
            .get("battery")
            .and_then(|b| b["state"].as_str().map(str::to_string))
            .unwrap_or_default(),
        "activity" => num(d, "cpu", &["load1"])
            .map(|l| format!("load {l:.2}"))
            .unwrap_or_default(),
        "storage" => num(d, "disk", &["volumes", "0", "total_bytes"])
            .map(|t| format!("of {}", gb(t)))
            .unwrap_or_default(),
        "network" => num(d, "net", &["tx_bps"])
            .map(|t| format!("up {}", rate(t)))
            .unwrap_or_default(),
        _ => String::new(),
    }
}
