//! dp-tiles tests: every catalog action on three display arrangements (the phase 5 gate), cycles, snap areas.

use super::snap;
use super::*;

/// The gate's three arrangements: one 1080p screen; laptop + bigger screen on its right (offset, panel on top);
/// a landscape screen with a portrait screen on its left.
fn arrangements() -> Vec<Vec<Rect>> {
    vec![
        vec![Rect::new(0, 32, 1920, 1048)],
        vec![
            Rect::new(0, 32, 1440, 868),
            Rect::new(1440, -200, 2560, 1440),
        ],
        vec![Rect::new(1080, 0, 2560, 1440), Rect::new(0, 0, 1080, 1920)],
    ]
}

fn inside(r: &Rect, a: &Rect) -> bool {
    r.w > 0
        && r.h > 0
        && r.x >= a.x
        && r.y >= a.y
        && r.x + r.w <= a.x + a.w
        && r.y + r.h <= a.y + a.h
}

#[test]
fn every_action_lands_inside_a_work_area_on_every_arrangement() {
    assert_eq!(actions().len(), 42);
    for mons in arrangements() {
        for (m, work) in mons.iter().enumerate() {
            let window = Rect::new(work.x + 100, work.y + 80, work.w / 3, work.h / 2);
            let c = Ctx {
                window,
                monitors: &mons,
                monitor: m,
                pre_snap: Some(Rect::new(work.x + 10, work.y + 10, 600, 400)),
            };
            for a in actions() {
                let p = apply(&a.id, &c);
                let single = mons.len() == 1 && a.id.ends_with("_display");
                assert_eq!(p.is_none(), single, "{} on {mons:?}", a.id);
                if let Some(p) = p {
                    assert!(
                        inside(&p.rect, &mons[p.monitor]),
                        "{} -> {:?} outside {:?}",
                        a.id,
                        p.rect,
                        mons[p.monitor]
                    );
                }
            }
        }
    }
}

#[test]
fn halves_thirds_and_sixths_tile_without_gaps() {
    let work = Rect::new(0, 32, 1921, 1047); // odd sizes: rounding must not leave a pixel
    let mons = [work];
    let c = Ctx {
        window: work,
        monitors: &mons,
        monitor: 0,
        pre_snap: None,
    };
    let r = |id: &str| apply(id, &c).unwrap().rect;
    assert_eq!(r("left_half").x + r("left_half").w, r("right_half").x);
    assert_eq!(r("left_half").w + r("right_half").w, work.w);
    assert_eq!(r("first_third").x + r("first_third").w, r("centre_third").x);
    assert_eq!(r("centre_third").x + r("centre_third").w, r("last_third").x);
    assert_eq!(r("last_third").x + r("last_third").w, work.x + work.w);
    assert_eq!(
        r("top_left_sixth").y + r("top_left_sixth").h,
        r("bottom_left_sixth").y
    );
    assert_eq!(r("maximise"), work);
}

#[test]
fn size_and_place_actions() {
    let work = Rect::new(0, 0, 2000, 1000);
    let mons = [work];
    let win = Rect::new(300, 200, 800, 400);
    let c = Ctx {
        window: win,
        monitors: &mons,
        monitor: 0,
        pre_snap: None,
    };
    let r = |id: &str| apply(id, &c).unwrap().rect;
    assert_eq!(r("centre"), Rect::new(600, 300, 800, 400));
    assert_eq!(r("maximise_height"), Rect::new(300, 0, 800, 1000));
    assert_eq!(r("maximise_width"), Rect::new(0, 200, 2000, 400));
    assert_eq!(r("larger"), Rect::new(200, 150, 1000, 500));
    assert_eq!(r("smaller"), Rect::new(400, 250, 600, 300));
    assert_eq!(r("move_right"), Rect::new(1200, 200, 800, 400));
    assert_eq!(r("move_down"), Rect::new(300, 600, 800, 400));
    assert!(apply("restore", &c).is_none(), "nothing to restore");
    assert!(apply("nope", &c).is_none());
}

#[test]
fn next_display_keeps_the_share() {
    let mons = [Rect::new(0, 0, 1000, 800), Rect::new(1000, 0, 2000, 1600)];
    let half = Rect::new(0, 0, 500, 800);
    let c = Ctx {
        window: half,
        monitors: &mons,
        monitor: 0,
        pre_snap: None,
    };
    let p = apply("next_display", &c).unwrap();
    assert_eq!((p.monitor, p.rect), (1, Rect::new(1000, 0, 1000, 1600)));
    assert_eq!(
        apply("previous_display", &c).unwrap().monitor,
        1,
        "wraps around"
    );
    assert_eq!(monitor_of(&Rect::new(1500, 100, 10, 10), &mons), 1);
}

#[test]
fn repeating_left_half_cycles() {
    assert_eq!(cycled("left_half", None), "left_half");
    assert_eq!(cycled("left_half", Some("left_half")), "first_two_thirds");
    assert_eq!(cycled("left_half", Some("first_two_thirds")), "first_third");
    assert_eq!(cycled("left_half", Some("first_third")), "left_half");
    assert_eq!(cycled("left_half", Some("right_half")), "left_half");
    assert_eq!(cycled("maximise", Some("maximise")), "maximise");
    assert_eq!(name("first_two_thirds"), "First two thirds");
}

#[test]
fn snap_areas_and_maps() {
    let screen = Rect::new(0, 0, 1920, 1080);
    let work = Rect::new(0, 32, 1920, 1048);
    assert_eq!(snap::area(0, 500, &work, &screen), Some("left"));
    assert_eq!(snap::area(1919, 500, &work, &screen), Some("right"));
    assert_eq!(snap::area(900, 33, &work, &screen), Some("top"));
    assert_eq!(snap::area(900, 1079, &work, &screen), Some("bottom"));
    assert_eq!(snap::area(0, 40, &work, &screen), Some("top_left"));
    assert_eq!(snap::area(1900, 1079, &work, &screen), Some("bottom_right"));
    assert_eq!(snap::area(900, 500, &work, &screen), None);
    assert_eq!(snap::action("top", &work).as_deref(), Some("maximise"));
    let portrait = Rect::new(0, 0, 1080, 1920);
    assert_eq!(snap::action("top", &portrait).as_deref(), Some("top_half"));
    // Every mapped action exists.
    for a in [
        "left",
        "right",
        "top",
        "bottom",
        "top_left",
        "top_right",
        "bottom_left",
        "bottom_right",
    ] {
        for w in [work, portrait] {
            let id = snap::action(a, &w).unwrap();
            assert!(actions().iter().any(|x| x.id == id), "{id}");
        }
    }
}
