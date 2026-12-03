//! Face unlock core: policy (off by default, lockouts), liveness (fails closed on spoofs), Howdy doctor, PAM gate.
//!
//! Linux matching is Howdy's (PAM, IR camera required); DockPlus never sees the password. The gate
//! (`dockplus-unlock-gate`, run by pam_exec before Howdy) applies the policy. macOS will use `liveness`
//! with Vision landmarks (docs/plan/unlock.md).

pub mod gate;
pub mod howdy;
pub mod liveness;
mod liveness_challenge;
mod liveness_geometry;
pub mod policy;

use serde::{Deserialize, Serialize};

/// How sure a match must be. Liveness is never relaxed: Strict only adds the head-turn challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strictness {
    Relaxed,
    #[default]
    Standard,
    Strict,
}

impl Strictness {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "relaxed" => Some(Self::Relaxed),
            "standard" => Some(Self::Standard),
            "strict" => Some(Self::Strict),
            _ => None,
        }
    }

    /// Minimum embedding similarity (cosine) to accept a face (macOS matcher; Howdy has its own certainty).
    pub fn min_similarity(self) -> f64 {
        match self {
            Self::Relaxed => 0.80,
            Self::Standard => 0.86,
            Self::Strict => 0.90,
        }
    }
}

/// Cosine similarity of two embeddings (0 when either is empty or the lengths differ).
pub fn similarity(a: &[f32], b: &[f32]) -> f64 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let (mut ab, mut aa, mut bb) = (0f64, 0f64, 0f64);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (*x as f64, *y as f64);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    if aa == 0.0 || bb == 0.0 {
        0.0
    } else {
        ab / (aa.sqrt() * bb.sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_and_strictness() {
        assert!((similarity(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-9);
        assert_eq!(similarity(&[1.0], &[1.0, 2.0]), 0.0);
        assert!(Strictness::Strict.min_similarity() > Strictness::Relaxed.min_similarity());
        assert_eq!(Strictness::parse("strict"), Some(Strictness::Strict));
        assert_eq!(Strictness::default(), Strictness::Standard);
    }
}
