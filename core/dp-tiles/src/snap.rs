//! Snap areas: the edge and corner zones of a display for window drags, and the action mapped to each.

use crate::{catalog, Rect};

/// How close to an edge counts as "at the edge" (px), and how far along it a corner reaches.
pub const EDGE: i32 = 12;
pub const CORNER: i32 = 80;

/// The zones of one display, corners first (the first zone holding the pointer wins).
/// Side edges are the screen's (a panel may sit between the work area and the edge); top is the work area's.
pub fn zones(work: &Rect, screen: &Rect) -> Vec<(&'static str, Rect)> {
    let (sx0, sx1, sy1) = (screen.x, screen.x + screen.w, screen.y + screen.h);
    let (wy0, wy1) = (work.y, work.y + work.h);
    let full_h = sy1 - wy0;
    let r = Rect::new;
    let corner = |x: i32, y: i32, w: i32, h: i32| r(x, y, w, h);
    vec![
        // Corners: an L of edge strips near each corner.
        ("top_left", corner(sx0, wy0, CORNER, EDGE + 1)),
        ("top_left", corner(sx0, wy0, EDGE + 1, CORNER)),
        ("top_right", corner(sx1 - CORNER, wy0, CORNER, EDGE + 1)),
        ("top_right", corner(sx1 - EDGE - 1, wy0, EDGE + 1, CORNER)),
        ("bottom_left", corner(sx0, sy1 - EDGE - 1, CORNER, EDGE + 1)),
        (
            "bottom_left",
            corner(sx0, wy1 - CORNER, EDGE + 1, sy1 - wy1 + CORNER),
        ),
        (
            "bottom_right",
            corner(sx1 - CORNER, sy1 - EDGE - 1, CORNER, EDGE + 1),
        ),
        (
            "bottom_right",
            corner(sx1 - EDGE - 1, wy1 - CORNER, EDGE + 1, sy1 - wy1 + CORNER),
        ),
        ("left", r(sx0, wy0, EDGE + 1, full_h)),
        ("right", r(sx1 - EDGE - 1, wy0, EDGE + 1, full_h)),
        ("top", r(sx0, wy0, sx1 - sx0, EDGE + 1)),
        ("bottom", r(sx0, sy1 - EDGE - 1, sx1 - sx0, EDGE + 1)),
    ]
}

/// The area under the pointer (left, top_right, …), or None away from the edges.
pub fn area(x: i32, y: i32, work: &Rect, screen: &Rect) -> Option<&'static str> {
    zones(work, screen)
        .into_iter()
        .find(|(_, z)| x >= z.x && x < z.x + z.w && y >= z.y && y < z.y + z.h)
        .map(|(a, _)| a)
}

/// The action for an area; portrait screens use their own map.
pub fn action(area: &str, work: &Rect) -> Option<String> {
    let map = if work.h > work.w {
        &catalog().snap_portrait
    } else {
        &catalog().snap_landscape
    };
    map.get(area).cloned()
}
