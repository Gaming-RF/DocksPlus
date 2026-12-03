//! Synthetic faces for the spoof tests: an 11-point 3D head, pinhole camera, photos / screens / videos of it.

use dp_unlock::liveness::{Challenge, Frame, Turn};

pub type P3 = (f64, f64, f64);

/// LANDMARKS order, millimetres; x right, y down, z toward the camera.
pub const HEAD: [P3; 11] = [
    (-45.0, 0.0, 0.0),
    (-15.0, 0.0, 2.0),
    (15.0, 0.0, 2.0),
    (45.0, 0.0, 0.0),
    (0.0, 35.0, 30.0),
    (0.0, 5.0, 12.0),
    (-25.0, 65.0, 8.0),
    (25.0, 65.0, 8.0),
    (0.0, 100.0, 0.0),
    (-65.0, 40.0, -25.0),
    (65.0, 40.0, -25.0),
];
pub const PIVOT: P3 = (0.0, 40.0, -80.0);
pub const F: f64 = 800.0;
pub const DT: u64 = 33;

pub struct Noise(pub u64);
impl Noise {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64 / (1u64 << 53) as f64) - 0.5
    }
}

pub fn rot((x, y, z): P3, yaw: f64, pitch: f64) -> P3 {
    let (sy, cy) = yaw.to_radians().sin_cos();
    let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
    let (sp, cp) = pitch.to_radians().sin_cos();
    (x, y * cp - z * sp, y * sp + z * cp)
}

/// Pinhole camera: the scene point (z toward the camera) at `dist` mm.
pub fn project((x, y, z): P3, dist: f64) -> (f64, f64) {
    let d = dist - z;
    (320.0 + F * x / d, 240.0 + F * y / d)
}

#[derive(Clone, Copy)]
pub struct Pose {
    pub yaw: f64,
    pub pitch: f64,
    pub dx: f64,
    pub dy: f64,
}

pub fn head_points(p: Pose, dist: f64) -> Vec<(f64, f64)> {
    HEAD.iter()
        .map(|&q| {
            let r = rot(
                (q.0 - PIVOT.0, q.1 - PIVOT.1, q.2 - PIVOT.2),
                p.yaw,
                p.pitch,
            );
            project(
                (r.0 + PIVOT.0 + p.dx, r.1 + PIVOT.1 + p.dy, r.2 + PIVOT.2),
                dist,
            )
        })
        .collect()
}

/// A flat picture whose content is `image` (pixels of some camera at 320,240) printed `mm_per_px`
/// big, then posed like a head would be.
pub fn flat_points(image: &[(f64, f64)], mm_per_px: f64, p: Pose, dist: f64) -> Vec<(f64, f64)> {
    image
        .iter()
        .map(|&(u, v)| {
            let q = ((u - 320.0) * mm_per_px, (v - 240.0) * mm_per_px, 0.0);
            let r = rot(q, p.yaw, p.pitch);
            project((r.0 + p.dx, r.1 + p.dy, r.2), dist)
        })
        .collect()
}

#[derive(Clone, Copy, Default)]
pub struct Cues {
    pub ir: Option<bool>,
    pub moire: f64,
    pub bezel: bool,
}

pub fn frames(n: usize, seed: u64, cues: Cues, pts: impl Fn(u64) -> Vec<(f64, f64)>) -> Vec<Frame> {
    let mut noise = Noise(seed);
    (0..n as u64)
        .map(|i| {
            let t = i * DT;
            let points = pts(t)
                .into_iter()
                .map(|(x, y)| (x + 0.7 * noise.next(), y + 0.7 * noise.next()))
                .collect();
            Frame {
                t_ms: t,
                points,
                ir_face: cues.ir,
                moire: cues.moire,
                glare: 0.1,
                bezel: cues.bezel,
            }
        })
        .collect()
}

/// Natural sway (no challenge): a few degrees of yaw / pitch and a little drift.
pub fn sway(t: u64) -> Pose {
    let s = t as f64 / 1000.0;
    Pose {
        yaw: 12.0 * (s * 2.1).sin(),
        pitch: 4.0 * (s * 1.3).sin(),
        dx: 6.0 * (s * 0.9).sin(),
        dy: 3.0 * (s * 1.7).cos(),
    }
}

/// A person following the prompts: react 350 ms, turn 30° in 250 ms, hold 200, back in 250.
pub fn follower(ch: &Challenge) -> impl Fn(u64) -> Pose + '_ {
    move |t| {
        let mut yaw = 0.0;
        for &(turn, shown) in &ch.steps {
            let k = t as f64 - shown as f64 - 350.0;
            let a = if k < 0.0 {
                0.0
            } else if k < 250.0 {
                k / 250.0
            } else if k < 450.0 {
                1.0
            } else if k < 700.0 {
                1.0 - (k - 450.0) / 250.0
            } else {
                0.0
            };
            yaw += a * if turn == Turn::Right { 30.0 } else { -30.0 };
        }
        let s = t as f64 / 1000.0;
        Pose {
            yaw: yaw + 1.5 * (s * 3.0).sin(),
            pitch: 2.0 * (s * 1.1).sin(),
            dx: 2.0 * s.sin(),
            dy: 0.0,
        }
    }
}

/// Random 3-step challenges: each prompt 1.1-3.1 s after the previous one, from 600-1600 ms.
pub fn challenges(count: usize, seed: u64) -> Vec<Challenge> {
    let mut r = Noise(seed);
    (0..count)
        .map(|_| {
            let mut t = 600 + ((r.next() + 0.5) * 1000.0) as u64;
            let steps = (0..3)
                .map(|_| {
                    let turn = if r.next() < 0.0 {
                        Turn::Left
                    } else {
                        Turn::Right
                    };
                    let step = (turn, t);
                    t += 1100 + ((r.next() + 0.5) * 2000.0) as u64;
                    step
                })
                .collect();
            Challenge { steps }
        })
        .collect()
}

pub fn len_for(ch: &Challenge) -> usize {
    (ch.steps.iter().map(|s| s.1).max().unwrap_or(0) / DT + 40) as usize
}
