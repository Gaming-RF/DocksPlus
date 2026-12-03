//! dp-tiles: where a window goes for each Tiles action (catalog/tiles-actions.toml). Pure geometry in pixels.

pub mod snap;
pub mod tools;

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// A rectangle in global pixels (matches `type.TileRect` in api/dockplus.api.toml).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    fn centre(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    /// Fraction [fx, fy, fw, fh] of this area, edges rounded so neighbours never gap or overlap.
    pub fn part(&self, f: [f64; 4]) -> Rect {
        let edge = |o: i32, len: i32, t: f64| o + (len as f64 * t).round() as i32;
        let (x0, x1) = (
            edge(self.x, self.w, f[0]),
            edge(self.x, self.w, f[0] + f[2]),
        );
        let (y0, y1) = (
            edge(self.y, self.h, f[1]),
            edge(self.y, self.h, f[1] + f[3]),
        );
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    /// Moved and shrunk as needed to sit inside `area`.
    pub fn clamp_into(&self, area: &Rect) -> Rect {
        let w = self.w.min(area.w).max(1);
        let h = self.h.min(area.h).max(1);
        let x = self.x.clamp(area.x, area.x + area.w - w);
        let y = self.y.clamp(area.y, area.y + area.h - h);
        Rect::new(x, y, w, h)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Action {
    pub id: String,
    pub group: String,
    pub key: String,
    pub rect: Option<[f64; 4]>,
}

#[derive(Debug, Deserialize)]
struct Catalog {
    action: Vec<Action>,
    cycle: std::collections::BTreeMap<String, Vec<String>>,
    snap_landscape: std::collections::BTreeMap<String, String>,
    snap_portrait: std::collections::BTreeMap<String, String>,
}

fn catalog() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| {
        toml::from_str(include_str!("../../../catalog/tiles-actions.toml"))
            .expect("tiles-actions.toml")
    })
}

pub fn actions() -> &'static [Action] {
    &catalog().action
}

/// "left_half" -> "Left half" (the glass preview and menus use it).
pub fn name(id: &str) -> String {
    let s = id.replace('_', " ");
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// Repeating an action on the same window steps through its cycle (left half -> two thirds -> one third).
pub fn cycled(action: &str, previous: Option<&str>) -> String {
    let Some(list) = catalog().cycle.get(action) else {
        return action.to_string();
    };
    match previous.and_then(|p| list.iter().position(|x| x == p)) {
        Some(i) => list[(i + 1) % list.len()].clone(),
        None => action.to_string(),
    }
}

/// Everything an action needs to know.
#[derive(Debug, Clone)]
pub struct Ctx<'a> {
    pub window: Rect,
    /// Work areas (screen minus panels and docks) of every monitor; `monitor` indexes it.
    pub monitors: &'a [Rect],
    pub monitor: usize,
    /// The window's size before it was first snapped, for "restore".
    pub pre_snap: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub rect: Rect,
    pub monitor: usize,
}

/// Larger / smaller step: a twentieth of the work area on each side.
const STEP: i32 = 20;

/// Where the window goes; None when the action does not apply (unknown, nothing to restore, one display).
pub fn apply(action: &str, c: &Ctx) -> Option<Placement> {
    let work = *c.monitors.get(c.monitor)?;
    let a = actions().iter().find(|a| a.id == action)?;
    let w = c.window;
    let on = |rect: Rect| {
        Some(Placement {
            rect,
            monitor: c.monitor,
        })
    };
    if let Some(f) = a.rect {
        return on(work.part(f));
    }
    match action {
        "maximise_height" => on(Rect::new(w.x, work.y, w.w, work.h).clamp_into(&work)),
        "maximise_width" => on(Rect::new(work.x, w.y, work.w, w.h).clamp_into(&work)),
        "larger" | "smaller" => {
            let (dx, dy) = (work.w / STEP, work.h / STEP);
            let (sx, sy) = if action == "larger" {
                (dx, dy)
            } else {
                (-dx, -dy)
            };
            let r = Rect::new(
                w.x - sx,
                w.y - sy,
                (w.w + 2 * sx).max(work.w / 5),
                (w.h + 2 * sy).max(work.h / 5),
            );
            on(r.clamp_into(&work))
        }
        "centre" => {
            let r = Rect::new(
                work.x + (work.w - w.w) / 2,
                work.y + (work.h - w.h) / 2,
                w.w,
                w.h,
            );
            on(r.clamp_into(&work))
        }
        "restore" => on(c.pre_snap?.clamp_into(&work)),
        "move_left" => on(Rect::new(work.x, w.y, w.w, w.h).clamp_into(&work)),
        "move_right" => on(Rect::new(work.x + work.w - w.w, w.y, w.w, w.h).clamp_into(&work)),
        "move_up" => on(Rect::new(w.x, work.y, w.w, w.h).clamp_into(&work)),
        "move_down" => on(Rect::new(w.x, work.y + work.h - w.h, w.w, w.h).clamp_into(&work)),
        "next_display" | "previous_display" => {
            let n = c.monitors.len();
            if n < 2 {
                return None;
            }
            let to = if action == "next_display" {
                (c.monitor + 1) % n
            } else {
                (c.monitor + n - 1) % n
            };
            Some(Placement {
                rect: carry(w, &work, &c.monitors[to]),
                monitor: to,
            })
        }
        _ => None,
    }
}

/// Same place and share of the screen on another display (a left half stays a left half).
pub fn carry(w: Rect, from: &Rect, to: &Rect) -> Rect {
    let f = |v: i32, o: i32, len: i32| (v - o) as f64 / len.max(1) as f64;
    to.part([
        f(w.x, from.x, from.w),
        f(w.y, from.y, from.h),
        w.w as f64 / from.w.max(1) as f64,
        w.h as f64 / from.h.max(1) as f64,
    ])
    .clamp_into(to)
}

/// Which monitor holds most of the window (by centre; falls back to the first).
pub fn monitor_of(w: &Rect, monitors: &[Rect]) -> usize {
    let (cx, cy) = w.centre();
    monitors
        .iter()
        .position(|m| cx >= m.x && cx < m.x + m.w && cy >= m.y && cy < m.y + m.h)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
