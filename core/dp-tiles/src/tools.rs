//! Tiles tools geometry: size-picker grid cells -> a window rect, and Todo mode's side strip and the rest.

use crate::Rect;

/// Grid sizes the picker allows (plan: 4×3 to 12×8).
pub const COLS: (u32, u32) = (4, 12);
pub const ROWS: (u32, u32) = (3, 8);

/// The rect covering grid cells (c0, r0)..=(c1, r1) of `work` cut into cols × rows (corners in any order).
pub fn grid(work: &Rect, cols: u32, rows: u32, a: (u32, u32), b: (u32, u32)) -> Rect {
    let (cols, rows) = (cols.clamp(COLS.0, COLS.1), rows.clamp(ROWS.0, ROWS.1));
    let (c0, c1) = (a.0.min(b.0).min(cols - 1), a.0.max(b.0).min(cols - 1));
    let (r0, r1) = (a.1.min(b.1).min(rows - 1), a.1.max(b.1).min(rows - 1));
    let (fc, fr) = (cols as f64, rows as f64);
    work.part([
        c0 as f64 / fc,
        r0 as f64 / fr,
        (c1 - c0 + 1) as f64 / fc,
        (r1 - r0 + 1) as f64 / fr,
    ])
}

/// Todo mode: (strip, rest) of a work area; side is left | right, percent of the width 10-50.
pub fn todo_split(work: &Rect, side: &str, percent: u32) -> (Rect, Rect) {
    let f = percent.clamp(10, 50) as f64 / 100.0;
    if side == "left" {
        (
            work.part([0.0, 0.0, f, 1.0]),
            work.part([f, 0.0, 1.0 - f, 1.0]),
        )
    } else {
        (
            work.part([1.0 - f, 0.0, f, 1.0]),
            work.part([0.0, 0.0, 1.0 - f, 1.0]),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_cells_and_strip() {
        let w = Rect::new(0, 30, 1200, 800);
        assert_eq!(
            grid(&w, 6, 4, (0, 0), (2, 3)),
            Rect::new(0, 30, 600, 800),
            "left half"
        );
        assert_eq!(
            grid(&w, 6, 4, (5, 3), (3, 2)),
            Rect::new(600, 430, 600, 400),
            "corners swapped"
        );
        assert_eq!(
            grid(&w, 6, 4, (9, 9), (9, 9)),
            Rect::new(1000, 630, 200, 200),
            "clamped to the last cell"
        );
        let (strip, rest) = todo_split(&w, "right", 25);
        assert_eq!(
            (strip, rest),
            (Rect::new(900, 30, 300, 800), Rect::new(0, 30, 900, 800))
        );
        assert_eq!(todo_split(&w, "left", 99).0.w, 600, "at most half");
    }
}
