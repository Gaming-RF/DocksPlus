//! COSMIC Widgets view: draws one WidgetFace (text, rings and bars as progress bars, calendar grid). Clocks show digital time.

use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{container, determinate_circular, determinate_linear, text, Column, Row};
use cosmic::Element;
use dp_client::WidgetFace;

use crate::widgets_app::Message;

/// "#rrggbb" or "rgba(r,g,b,a)".
pub fn colour(css: &str) -> Color {
    if let Some(h) = css.strip_prefix('#') {
        let v = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("ff"), 16).unwrap_or(255);
        return Color::from_rgb8(v(0), v(2), v(4));
    }
    let n: Vec<f32> = css
        .trim_start_matches("rgba(")
        .trim_end_matches(')')
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    match n.as_slice() {
        [r, g, b, a] => Color::from_rgba8(*r as u8, *g as u8, *b as u8, *a),
        _ => Color::WHITE,
    }
}

fn bar(v: f64) -> Element<'static, Message> {
    determinate_linear(v as f32).girth(6).into()
}

/// The face's time of day plus the seconds since it was fetched: clocks count on their own.
fn clock_text(f: &WidgetFace, elapsed_s: f64) -> String {
    let secs = (f.progress.unwrap_or(0.0) * 86_400.0 + elapsed_s) as i64;
    format!("{:02}:{:02}", secs / 3600 % 24, secs / 60 % 60)
}

pub fn view(face: Option<&WidgetFace>, elapsed_s: f64) -> Element<'_, Message> {
    let Some(f) = face else {
        return container(text::body("")).into();
    };
    let p = f.palette.as_ref();
    let bg = p.map_or(Color::from_rgba(0.12, 0.12, 0.13, 0.9), |p| colour(&p.bg));
    let fg = p.map_or(Color::WHITE, |p| colour(&p.fg));
    let dim = p.map_or(Color::from_rgb(0.65, 0.65, 0.68), |p| colour(&p.dim));
    let accent = p.map_or(Color::from_rgb(0.04, 0.52, 1.0), |p| colour(&p.accent));
    let small = f.size == "S";
    let mut col = Column::new().spacing(4);
    if !(f.kind == "clock" && small) {
        col = col.push(text::caption(f.title.clone()).class(cosmic::theme::Text::Color(dim)));
    }
    let big = |s: String| text::title2(s);
    match f.kind.as_str() {
        "clock" => {
            col = col.push(text::title1(clock_text(f, elapsed_s)).size(if small { 40 } else { 52 }))
        }
        "grid" if f.cells.iter().any(|c| !c.label.is_empty()) => {
            for week in f.cells.chunks(f.cols.max(1) as usize) {
                let mut row = Row::new().spacing(2);
                for c in week {
                    let colour = match c.mark {
                        2 => accent,
                        1 => dim,
                        _ => fg,
                    };
                    row = row.push(
                        text::caption(c.label.clone())
                            .class(cosmic::theme::Text::Color(colour))
                            .width(Length::Fill)
                            .align_x(Alignment::Center),
                    );
                }
                col = col.push(row);
            }
        }
        "grid" => {
            col = col.push(big(f.value.clone()));
            let done =
                f.cells.iter().filter(|c| c.mark >= 2).count() as f64 / f.cells.len().max(1) as f64;
            col = col.push(bar(done));
        }
        "ring" if f.style != "moon" => {
            let side = if small { 70.0 } else { 96.0 };
            col = col
                .push(determinate_circular(f.progress.unwrap_or(0.0) as f32).size(side))
                .push(big(f.value.clone()));
        }
        "ring" | "figure" => {
            col = col.push(big(f.value.clone()));
            if let Some(v) = f.progress.filter(|_| f.style != "moon") {
                col = col.push(bar(v));
            }
        }
        "bars" => {
            col = col.push(big(f.value.clone()));
            for (i, v) in f.bars.iter().enumerate() {
                if let Some(l) = f.lines.get(i) {
                    col = col.push(text::caption(l.clone()).class(cosmic::theme::Text::Color(dim)));
                }
                col = col.push(bar(*v));
            }
        }
        "image" => {
            if let Some(path) = &f.image {
                col = col.push(
                    cosmic::widget::image(path.clone())
                        .width(Length::Fill)
                        .height(Length::Fill),
                );
            }
        }
        "unavailable" => {}
        _ => col = col.push(big(f.value.clone())),
    }
    if !f.detail.is_empty() && f.kind != "clock"
        || (f.kind == "clock" && !small && !f.detail.is_empty())
    {
        col = col.push(text::body(f.detail.clone()).class(cosmic::theme::Text::Color(dim)));
    }
    if f.kind != "bars" {
        for l in f.lines.iter().take(if small { 0 } else { 8 }) {
            col = col.push(text::caption(l.clone()).class(cosmic::theme::Text::Color(dim)));
        }
    }
    container(col.padding(16))
        .width(Length::Fill)
        .height(Length::Fill)
        .class(cosmic::theme::Container::custom(move |_| {
            container::Style {
                background: Some(bg.into()),
                text_color: Some(fg),
                icon_color: Some(fg),
                border: Border {
                    radius: 22.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                },
                ..Default::default()
            }
        }))
        .into()
}
