//! Liveness: is this a real head in front of the camera? Fails closed: anything short of a clear yes is no.
//!
//! Inputs are per-frame face landmarks (LANDMARKS order, image pixels) plus screen cues from the shell.
//! - A photo or a screen is flat: every frame is one homography of the first, even while it moves.
//!   A real head turning shows parallax (the nose moves against the eyes), which no homography fits.
//! - A screen replaying a video of a real head has parallax, so screens are caught by cues (bezel, moiré,
//!   no face in infrared) and by the head-turn challenge: random turns at random times a recording cannot follow.
//!   The challenge is always on without an IR camera, and on in Strict.

use crate::liveness_challenge::{follows, median};
use crate::liveness_geometry::dist;
pub use crate::liveness_geometry::misfits;
use crate::Strictness;

/// Landmark order the shells send (image coordinates, y down).
pub const LANDMARKS: [&str; 11] = [
    "left_eye_outer",
    "left_eye_inner",
    "right_eye_inner",
    "right_eye_outer",
    "nose_tip",
    "nose_bridge",
    "mouth_left",
    "mouth_right",
    "chin",
    "left_cheek",
    "right_cheek",
];
const NOSE: usize = 4;

pub const MIN_FRAMES: usize = 8;
pub const MIN_SPAN_MS: u64 = 300;
/// Bigger than this (median per frame, 0..1) = a screen's pixel grid.
pub const MOIRE: f64 = 0.5;
/// Bigger than this = a glossy flat surface reflecting evenly.
pub const GLARE: f64 = 0.6;
/// Share of IR frames that may miss the face (blinks, dropped frames).
pub const IR_MISS: f64 = 0.2;
/// Least shape change (affine misfit / eye span) before flatness can be judged.
pub const MIN_DEFORM: f64 = 0.010;
/// Homography misfit (/ eye span) at or below this in every moving frame = flat.
pub const FLAT: f64 = 0.012;
/// Yaw (nose offset / eye span) that counts as a turn.
pub const TURN: f64 = 0.12;
/// A turn must happen this long after its prompt (not before: reaction time) ...
pub const REACT_MIN_MS: u64 = 150;
/// ... and no later than this.
pub const REACT_MAX_MS: u64 = 900;
/// Challenge turns needed without an IR camera (a replayed video must guess every direction and moment).
pub const STEPS_NO_IR: usize = 3;
/// Challenge turns Strict adds on an IR camera.
pub const STEPS_STRICT: usize = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub t_ms: u64,
    pub points: Vec<(f64, f64)>,
    /// Face seen by the IR camera in this frame (None = no IR camera).
    pub ir_face: Option<bool>,
    pub moire: f64,
    pub glare: f64,
    /// A rectangular screen edge around the face.
    pub bezel: bool,
}

/// Turn direction in image coordinates (the shell mirrors its prompt arrows to match).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Left,
    Right,
}

/// Prompts shown at random times; each must be followed within the reaction window.
#[derive(Debug, Clone, PartialEq)]
pub struct Challenge {
    pub steps: Vec<(Turn, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Live,
    Spoof(&'static str),
    /// Not enough to decide: also no unlock (look again).
    Unsure(&'static str),
}

impl Verdict {
    pub fn may_unlock(&self) -> bool {
        *self == Verdict::Live
    }
}

fn eye_span(p: &[(f64, f64)]) -> f64 {
    dist(p[0], p[3])
}

/// Nose offset from the eye midpoint along the eye line, over the eye span (+ = image right).
pub fn yaw(p: &[(f64, f64)]) -> f64 {
    let (l, r) = (p[0], p[3]);
    let mid = ((l.0 + r.0) / 2.0, (l.1 + r.1) / 2.0);
    let axis = ((r.0 - l.0), (r.1 - l.1));
    let len = (axis.0 * axis.0 + axis.1 * axis.1).sqrt();
    if len == 0.0 {
        return 0.0;
    }
    ((p[NOSE].0 - mid.0) * axis.0 + (p[NOSE].1 - mid.1) * axis.1) / (len * len)
}

/// The decision. Only `Live` may unlock.
pub fn check(frames: &[Frame], strictness: Strictness, challenge: Option<&Challenge>) -> Verdict {
    let n = LANDMARKS.len();
    let ok_points = |f: &Frame| {
        f.points.len() == n && f.points.iter().all(|p| p.0.is_finite() && p.1.is_finite())
    };
    if frames.len() < MIN_FRAMES || !frames.iter().all(ok_points) {
        return Verdict::Unsure("not enough frames");
    }
    if frames.last().unwrap().t_ms.saturating_sub(frames[0].t_ms) < MIN_SPAN_MS {
        return Verdict::Unsure("not enough frames");
    }
    if frames.iter().any(|f| f.bezel) {
        return Verdict::Spoof("screen edge in view");
    }
    if median(frames.iter().map(|f| f.moire).collect()) > MOIRE {
        return Verdict::Spoof("screen pattern");
    }
    if median(frames.iter().map(|f| f.glare).collect()) > GLARE {
        return Verdict::Spoof("glossy flat surface");
    }
    let ir: Vec<bool> = frames.iter().filter_map(|f| f.ir_face).collect();
    let has_ir = ir.len() == frames.len();
    if !ir.is_empty() && ir.iter().filter(|s| !**s).count() as f64 > IR_MISS * ir.len() as f64 {
        return Verdict::Spoof("no face in infrared");
    }
    let mut deform = 0f64;
    let mut flat = true;
    for f in &frames[1..] {
        let span = eye_span(&f.points);
        let Some((aff, hom)) = misfits(&frames[0].points, &f.points) else {
            return Verdict::Unsure("face not found");
        };
        if span <= 0.0 {
            return Verdict::Unsure("face not found");
        }
        let (aff, hom) = (aff / span, hom / span);
        deform = deform.max(aff);
        if aff >= MIN_DEFORM && hom > FLAT {
            flat = false;
        }
    }
    if deform < MIN_DEFORM {
        return Verdict::Unsure("move your head a little");
    }
    if flat {
        return Verdict::Spoof("flat picture");
    }
    let steps = if !has_ir {
        STEPS_NO_IR
    } else if strictness == Strictness::Strict {
        STEPS_STRICT
    } else {
        0
    };
    if steps > 0 {
        match challenge {
            None => return Verdict::Unsure("needs the head-turn challenge"),
            Some(c) => {
                if let Err(v) = follows(frames, c, steps) {
                    return v;
                }
            }
        }
    }
    Verdict::Live
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_are_exact_for_their_own_model() {
        let a: Vec<(f64, f64)> = (0..11)
            .map(|i| ((i * 37 % 100) as f64, (i * 53 % 90) as f64))
            .collect();
        let h = |(x, y): (f64, f64)| {
            let w = 0.0004 * x + 0.0002 * y + 1.0;
            (
                (1.1 * x + 0.1 * y + 5.0) / w,
                (-0.05 * x + 0.9 * y + 3.0) / w,
            )
        };
        let b: Vec<_> = a.iter().map(|&p| h(p)).collect();
        let (aff, hom) = misfits(&a, &b).unwrap();
        assert!(hom < 1e-6 && aff > 0.01, "aff {aff} hom {hom}");
        assert_eq!(
            check(&[], Strictness::Standard, None),
            Verdict::Unsure("not enough frames")
        );
    }
}
