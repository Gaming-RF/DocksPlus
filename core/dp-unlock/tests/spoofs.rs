//! Phase 8 gate: liveness fails closed on every tested spoof (printed photo, phone screen, replayed video) and lets a real head in.
//!
//! Synthetic but geometric: an 11-point 3D head is posed and projected through a pinhole camera with pixel noise.
//! A photo / screen is that head flattened onto a plane which is then tilted and moved; a video is a recording
//! of a real head (with its parallax) shown on a moving screen.

use dp_unlock::liveness::{check, Verdict};
use dp_unlock::Strictness;

#[path = "synth/face_synth.rs"]
mod face_synth;
use face_synth::*;

const IR: Cues = Cues {
    ir: Some(true),
    moire: 0.05,
    bezel: false,
};
const RGB: Cues = Cues {
    ir: None,
    moire: 0.05,
    bezel: false,
};

#[test]
fn a_real_head_gets_in() {
    let f = frames(60, 1, IR, |t| head_points(sway(t), 450.0));
    assert_eq!(
        check(&f, Strictness::Standard, None),
        Verdict::Live,
        "IR camera, Standard: no challenge needed"
    );
    assert_eq!(check(&f, Strictness::Relaxed, None), Verdict::Live);
    for (i, ch) in challenges(40, 7).iter().enumerate() {
        let f = frames(len_for(ch), i as u64, RGB, |t| {
            head_points(follower(ch)(t), 450.0)
        });
        assert_eq!(
            check(&f, Strictness::Standard, Some(ch)),
            Verdict::Live,
            "RGB + challenge {i}: {ch:?}"
        );
        let f = frames(len_for(ch), i as u64, IR, |t| {
            head_points(follower(ch)(t), 450.0)
        });
        assert_eq!(
            check(&f, Strictness::Strict, Some(ch)),
            Verdict::Live,
            "IR Strict + challenge {i}"
        );
    }
}

#[test]
fn a_real_head_still_needs_what_the_mode_asks() {
    let f = frames(60, 2, RGB, |t| head_points(sway(t), 450.0));
    assert!(
        !check(&f, Strictness::Standard, None).may_unlock(),
        "RGB without a challenge"
    );
    let f = frames(60, 2, IR, |t| head_points(sway(t), 450.0));
    assert!(
        !check(&f, Strictness::Strict, None).may_unlock(),
        "Strict without a challenge"
    );
    let still = Pose {
        yaw: 0.0,
        pitch: 0.0,
        dx: 0.0,
        dy: 0.0,
    };
    let f = frames(60, 3, IR, |_| head_points(still, 450.0));
    assert_eq!(
        check(&f, Strictness::Standard, None),
        Verdict::Unsure("move your head a little")
    );
    assert!(
        !check(&f[..5], Strictness::Standard, None).may_unlock(),
        "too few frames"
    );
}

#[test]
fn printed_photo_fails_closed() {
    let front = head_points(
        Pose {
            yaw: 0.0,
            pitch: 0.0,
            dx: 0.0,
            dy: 0.0,
        },
        450.0,
    );
    for strict in [
        Strictness::Relaxed,
        Strictness::Standard,
        Strictness::Strict,
    ] {
        for cues in [IR, RGB] {
            // Waved and tilted about like a head would move.
            let f = frames(60, 4, cues, |t| flat_points(&front, 0.56, sway(t), 450.0));
            // Small sways barely bend a photo's perspective: "move a little" or "flat", never in.
            let v = check(&f, strict, None);
            assert!(
                matches!(v, Verdict::Spoof("flat picture") | Verdict::Unsure(_)),
                "{strict:?}: {v:?}"
            );
            // Even tilted in perfect time with every prompt.
            for ch in challenges(10, 11) {
                let f = frames(len_for(&ch), 5, cues, |t| {
                    flat_points(&front, 0.56, follower(&ch)(t), 450.0)
                });
                assert_eq!(check(&f, strict, Some(&ch)), Verdict::Spoof("flat picture"));
            }
        }
    }
    let f = frames(60, 6, IR, |_| front.clone());
    assert!(
        !check(&f, Strictness::Relaxed, None).may_unlock(),
        "held still"
    );
}

#[test]
fn phone_screen_fails_closed() {
    let front = head_points(
        Pose {
            yaw: 0.0,
            pitch: 0.0,
            dx: 0.0,
            dy: 0.0,
        },
        450.0,
    );
    let at = |t| flat_points(&front, 0.3, sway(t), 250.0);
    let moire = Cues { moire: 0.7, ..RGB };
    let bezel = Cues { bezel: true, ..RGB };
    let ir_blank = Cues {
        ir: Some(false),
        ..RGB
    };
    for strict in [
        Strictness::Relaxed,
        Strictness::Standard,
        Strictness::Strict,
    ] {
        assert_eq!(
            check(&frames(60, 7, moire, at), strict, None),
            Verdict::Spoof("screen pattern")
        );
        assert_eq!(
            check(&frames(60, 7, bezel, at), strict, None),
            Verdict::Spoof("screen edge in view")
        );
        assert_eq!(
            check(&frames(60, 7, ir_blank, at), strict, None),
            Verdict::Spoof("no face in infrared")
        );
        assert!(
            !check(&frames(60, 7, RGB, at), strict, None).may_unlock(),
            "no cues: still flat"
        );
        let tilted = |t| flat_points(&front, 0.3, follower(&challenges(1, 5)[0])(t), 250.0);
        let ch = &challenges(1, 5)[0];
        assert_eq!(
            check(&frames(len_for(ch), 7, RGB, tilted), strict, Some(ch)),
            Verdict::Spoof("flat picture")
        );
    }
}

#[test]
fn replayed_video_fails_closed() {
    // The attacker recorded the owner following one challenge, and replays it on a screen held still-ish.
    let recorded = &challenges(1, 99)[0];
    let clip = |t| head_points(follower(recorded)(t), 450.0);
    let on_screen = |t: u64| {
        let hand = Pose {
            yaw: 3.0 * (t as f64 / 700.0).sin(),
            pitch: 2.0,
            dx: 1.0,
            dy: 0.0,
        };
        flat_points(&clip(t), 0.3, hand, 250.0)
    };
    let n = len_for(recorded) + 120;
    for strict in [
        Strictness::Relaxed,
        Strictness::Standard,
        Strictness::Strict,
    ] {
        // Screens show up as a pixel grid, an edge, or a blank face in infrared.
        for cues in [
            Cues { moire: 0.7, ..RGB },
            Cues { bezel: true, ..RGB },
            Cues {
                ir: Some(false),
                ..RGB
            },
        ] {
            assert!(!check(&frames(n, 8, cues, on_screen), strict, Some(recorded)).may_unlock());
        }
        // A perfect screen on a plain camera: has parallax, so only the challenge stops it.
        assert!(
            !check(&frames(n, 8, RGB, on_screen), strict, None).may_unlock(),
            "no challenge given"
        );
    }
    let tries = challenges(300, 1234);
    let passed: Vec<_> = tries
        .iter()
        .filter(|ch| {
            check(
                &frames(n, 9, RGB, on_screen),
                Strictness::Standard,
                Some(ch),
            )
            .may_unlock()
        })
        .collect();
    // Each passing challenge is one that happens to replay the recording; 3 failed looks lock face unlock.
    assert!(
        passed.iter().all(|ch| ch
            .steps
            .iter()
            .zip(&recorded.steps)
            .all(|(a, b)| a.0 == b.0)),
        "only a challenge with the recorded directions can pass"
    );
    let rate = passed.len() as f64 / tries.len() as f64;
    assert!(
        rate <= 0.02,
        "replayed video beat {} of {} random challenges",
        passed.len(),
        tries.len()
    );
    eprintln!(
        "replayed video vs random 3-turn challenges: {}/{} passed",
        passed.len(),
        tries.len()
    );
}
