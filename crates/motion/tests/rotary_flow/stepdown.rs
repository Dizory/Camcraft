//! #7470: Rotary Flow's radial stepdown at the kernel, on a part that
//! is not round: an oval tube (semi-axes 10 and 6 about world Z) in a
//! round blank of radius 10.5. Over the major axis the blank holds half
//! a millimetre; over the minor axis it holds four and a half. So the
//! upper levels meet stock only near the minor axis, and their passes
//! must break into spans there. The pins:
//! - every ball centre of level k stands at least `r + a_k` off the
//!   part (swept between moves), and the passes ride that skin;
//! - no cut move lies wholly in air: each feed chord meets the blank.
//!   The links of a span (the plunge onto its first station, the
//!   radial feed retract off its last) are not cuts: they may stand in
//!   air for up to one station, as every Lift link does today;
//! - no air skip drops a move with stock on it: each feed move of the
//!   level planned without the skip that the ladder left out keeps its
//!   whole swept ball outside the blank, by the exact mesh distance;
//! - the refusals (a spiral style, no stock, a cap below the levels
//!   needed) name themselves.
//!
//! Gate map (#7470): covers camcraft_motion::multiaxis (rotary_flow_ladder,
//! rotary_ladder, rotary_flow_family) on this crate's own fixtures.
//!
//! Provenance: our own fixtures and the sim's own exact distance law;
//! nothing from vendor binaries.

use std::collections::HashSet;

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{
    rotary_flow_ladder, rotary_flow_leave, rotary_flow_levels, AxisControl, Ladder, RotaryLinkStyle,
};

use crate::fixture::*;

/// The oval's semi-axes, the blank's radius, the ball's radius.
const A: f64 = 10.0;
const B: f64 = 6.0;
const BLANK_R: f64 = 10.5;
const BALL_R: f64 = 2.0;
const LEAVE: f64 = 0.3;
const STEP: f64 = 1.0;

fn oval_r(th: f64) -> f64 {
    A * B / ((B * th.cos()).powi(2) + (A * th.sin()).powi(2)).sqrt()
}

/// The oval tube from v -5 to 5, open at both ends.
fn oval_tube() -> Vec<Triangle> {
    let (nth, nv) = (96usize, 10usize);
    let mut f = Vec::new();
    for i in 0..nth {
        let (th, thn) = (TAU * i as f64 / nth as f64, TAU * (i + 1) as f64 / nth as f64);
        for k in 0..nv {
            let (v0, v1) = (-5.0 + k as f64, -4.0 + k as f64);
            let (a, b, c, d) = (gp(oval_r(th), th, v0), gp(oval_r(thn), thn, v0), gp(oval_r(thn), thn, v1), gp(oval_r(th), th, v1));
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    f
}

/// The band's two closed guide rings on the oval, at v -2 and 2.
fn oval_pair() -> Vec<Vec<Point3>> {
    let nth = 96usize;
    let ring = |v: f64| (0..=nth).map(|i| {
        let th = TAU * (i % nth) as f64 / nth as f64;
        gp(oval_r(th), th, v)
    }).collect::<Vec<_>>();
    vec![ring(-2.0), ring(2.0)]
}

/// The round blank: a 96-gon prism of vertex radius 10.5, past the
/// tube's ends.
fn blank() -> Vec<Triangle> {
    prism(96, BLANK_R, -7.0, 7.0)
}

fn ladder() -> Ladder {
    Ladder { stepdown: STEP, max_passes: None }
}

fn tool() -> camcraft_motion::tools::Tool {
    ball(2.0 * BALL_R)
}

fn quiet() -> AxisControl {
    AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) }
}

/// The ball centre of every move, swept from the one before.
fn cuts(path: &Toolpath) -> Vec<(MoveKind, Point3, Point3)> {
    let mut prev = None;
    let mut out = Vec::new();
    for m in &path.moves {
        let c = center_of(m, BALL_R);
        if let (Some(a), Some(b)) = (prev, c) {
            out.push((m.kind, a, b));
        }
        prev = c.or(prev);
    }
    out
}

/// A move straight out along the radial: the feed retract and exit.
fn radial(a: Point3, b: Point3) -> bool {
    (b.z - a.z).abs() < 1e-9 && (a.x * b.y - a.y * b.x).abs() < 1e-6 * rho(a).max(1.0) && rho(b) > rho(a)
}

fn rho(q: Point3) -> f64 {
    q.x.hypot(q.y)
}

/// Whether the ball swept between the centres `a` and `b` meets the
/// blank: a centre inside its radius, or the swept segment within a
/// ball radius of its skin (the exact mesh distance).
fn meets_blank(a: Point3, b: Point3, skin: &[Triangle], slack: f64) -> bool {
    rho(a) < BLANK_R || rho(b) < BLANK_R || seg_dist(a, b, skin) <= BALL_R + slack
}

#[test]
fn every_level_keeps_its_own_allowance_and_rides_it() {
    let (facets, t) = (oval_tube(), tool());
    let q = params(&t, Some(1.0));
    let lv = rotary_flow_levels(&oval_pair(), &facets, Some(&blank()), &stated_axis(), &q, &quiet(), LEAVE, &ladder())
        .expect("the oval ladder plans");
    // 4.5 mm over the minor axis less the 0.3 left: 5 levels.
    let want = [4.3, 3.3, 2.3, 1.3, 0.3];
    let got: Vec<f64> = lv.cut.iter().map(|(a, _)| *a).collect();
    assert_eq!(got.len(), want.len(), "{got:?} / {:?}", lv.notes);
    for (a, (g, p)) in want.iter().zip(&lv.cut) {
        assert!((a - g).abs() < 1e-9, "{got:?}");
        let gaps: Vec<f64> = cuts(p)
            .into_iter()
            .filter(|(k, _, _)| *k == MoveKind::Feed)
            .map(|(_, x, y)| seg_dist(x, y, &facets))
            .collect();
        let low = gaps.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(low >= BALL_R + a - 1e-6, "level {a}: the swept ball comes {:.6} off the part", low - BALL_R);
        let on = gaps.iter().filter(|g| **g <= BALL_R + a + 0.05).count();
        assert!(on * 2 > gaps.len(), "level {a}: {on} of {} feed moves ride the offset skin", gaps.len());
    }
    assert!(lv.notes[0].contains("radial stepdown 1.000 mm") && lv.notes[0].contains("5 levels"), "{:?}", lv.notes);
}

#[test]
fn no_cut_move_lies_wholly_in_air() {
    let (facets, t, skin) = (oval_tube(), tool(), blank());
    let q = params(&t, Some(1.0));
    let path = rotary_flow_ladder(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &quiet(), LEAVE, &ladder())
        .expect("the oval ladder plans");
    assert!(path.is_chained() && path.all_finite());
    let mut feeds = 0;
    for (i, (kind, a, b)) in cuts(&path).into_iter().enumerate() {
        if kind == MoveKind::Rapid {
            // A rapid never meets the blank.
            assert!(!meets_blank(a, b, &skin, -1e-6), "move {i}: a rapid crosses the blank");
            continue;
        }
        if kind == MoveKind::Plunge || radial(a, b) {
            continue; // a span's link: the plunge on, the retract or exit off
        }
        feeds += 1;
        assert!(meets_blank(a, b, &skin, 0.01), "move {i} ({kind:?}) lies wholly in air: {a:?} -> {b:?}");
    }
    assert!(feeds > 100, "{feeds} feed moves");
    // The upper levels broke into spans: some air was skipped.
    assert!(path.notes.iter().any(|n| n.contains("level 1 of 5") && !n.contains("skipped 0 air")), "{:?}", path.notes);
}

#[test]
fn no_air_skip_drops_a_move_with_stock_on_it() {
    let (facets, t, skin) = (oval_tube(), tool(), blank());
    let q = params(&t, Some(1.0));
    let lv = rotary_flow_levels(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &quiet(), LEAVE, &ladder())
        .expect("the oval ladder plans");
    let mut dropped = 0;
    for (a, kept) in &lv.cut {
        // The same level, every pass whole: the kernel the ladder runs,
        // on the same link cylinders.
        let mut whole_q = params(&t, Some(1.0));
        whole_q.clearance = q.clearance.max(lv.hop);
        whole_q.retract = Some(lv.hop);
        let whole = rotary_flow_leave(&oval_pair(), &facets, &stated_axis(), &whole_q, &quiet(), *a).expect("the whole level plans");
        let key = |m: &camcraft_motion::cl::Move| (m.from.x.to_bits(), m.from.y.to_bits(), m.from.z.to_bits(), m.to.x.to_bits(), m.to.y.to_bits(), m.to.z.to_bits());
        let kept_set: HashSet<_> = kept.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(key).collect();
        let mut prev: Option<Point3> = None;
        for m in &whole.moves {
            let c = center_of(m, BALL_R);
            if let (Some(x), Some(y)) = (prev, c)
                && m.kind == MoveKind::Feed
                && !kept_set.contains(&key(m))
                && !radial(x, y)
            {
                // A cut chord the ladder left out (not a link move):
                // its whole swept ball stands outside the blank.
                dropped += 1;
                assert!(!meets_blank(x, y, &skin, 0.0), "level {a}: a dropped move meets the blank: {x:?} -> {y:?}");
            }
            prev = c.or(prev);
        }
    }
    assert!(dropped > 20, "the ladder skipped {dropped} cut moves - the fixture must exercise the skip");
}

#[test]
fn the_ladder_refuses_by_name() {
    let (facets, t, skin) = (oval_tube(), tool(), blank());
    let run = |q: &camcraft_motion::multiaxis::RotaryFlowParams<'_>, stock: Option<&[Triangle]>, l: Ladder| {
        rotary_flow_ladder(&oval_pair(), &facets, stock, &stated_axis(), q, &quiet(), LEAVE, &l).expect_err("refused").to_string()
    };
    let mut q = params(&t, Some(1.0));
    assert!(run(&q, None, ladder()).contains("a stepdown needs the setup's stock"));
    assert!(run(&q, Some(&skin), Ladder { stepdown: 1.0, max_passes: Some(4) }).contains("needs 5 levels, but max passes is 4"));
    assert!(run(&q, Some(&skin), Ladder { stepdown: -1.0, max_passes: None }).contains("stepdown must be a radial depth above 0"));
    assert!(run(&q, Some(&skin), Ladder { stepdown: 1.0, max_passes: Some(0) }).contains("max passes must be 1 or more"));
    for style in [RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap] {
        q.link_style = style;
        assert!(run(&q, Some(&skin), ladder()).contains("a stepdown needs the Lift link style"), "{style:?}");
    }
}
