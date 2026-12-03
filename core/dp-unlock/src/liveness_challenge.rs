//! Liveness challenge: did the head turn the prompted way, inside the reaction window, and wait for each prompt?

use crate::liveness::{yaw, Challenge, Frame, Turn, Verdict, REACT_MAX_MS, REACT_MIN_MS, TURN};

pub(crate) fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

pub(crate) fn follows(frames: &[Frame], ch: &Challenge, min_steps: usize) -> Result<(), Verdict> {
    let mut steps = ch.steps.clone();
    steps.sort_by_key(|s| s.1);
    if steps.len() < min_steps {
        return Err(Verdict::Unsure("needs the head-turn challenge"));
    }
    let first = steps[0].1;
    let before: Vec<f64> = frames
        .iter()
        .filter(|f| f.t_ms < first)
        .map(|f| yaw(&f.points))
        .collect();
    if before.len() < 2 {
        return Err(Verdict::Unsure("look ahead before the prompt"));
    }
    let base = median(before.clone());
    if before.iter().any(|y| (y - base).abs() > TURN / 2.0) {
        return Err(Verdict::Spoof("turned before the prompt"));
    }
    let off = |f: &Frame| yaw(&f.points) - base;
    // Since the last return to the middle the head must wait for the next prompt.
    let mut still_from = 0u64;
    for (turn, shown) in steps {
        if frames
            .iter()
            .any(|f| f.t_ms > still_from && f.t_ms < shown && off(f).abs() >= TURN)
        {
            return Err(Verdict::Spoof("turned before the prompt"));
        }
        let want = if turn == Turn::Right { 1.0 } else { -1.0 };
        let Some(hit) = frames
            .iter()
            .find(|f| f.t_ms >= shown && off(f).abs() >= TURN)
        else {
            return Err(Verdict::Unsure("did not turn"));
        };
        if off(hit) * want < 0.0 {
            return Err(Verdict::Spoof("turned the wrong way"));
        }
        if !(REACT_MIN_MS..=REACT_MAX_MS).contains(&(hit.t_ms - shown)) {
            return Err(Verdict::Spoof("turn did not match the prompt's timing"));
        }
        let Some(back) = frames
            .iter()
            .find(|f| f.t_ms > hit.t_ms && off(f).abs() < TURN / 2.0)
        else {
            return Err(Verdict::Unsure("did not come back to the middle"));
        };
        still_from = back.t_ms;
    }
    Ok(())
}
