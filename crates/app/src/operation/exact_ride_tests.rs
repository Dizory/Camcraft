//! The exact ride rule on hand-made moves (#6594 S3a part 2): which feeds it
//! proves and what it refuses. The gate around it is pinned in the
//! `chamfer_open_edges` suite.

use camcraft_geometry::level_edge::{FlatCurve, LevelEdge};

use super::*;
use crate::cl::Move;
use crate::geo2d::Point2;
use crate::geometry::Point3;

const TOP: f64 = 10.0;
const MM: f64 = 0.000_5;

/// A 20 x 10 square corner path: two level lines and a quarter circle.
fn edges() -> Vec<LevelEdge> {
    let e = |curve, ends| LevelEdge { curve, z: TOP, off_level: 0.0, gap: 0.001, ends };
    vec![
        e(FlatCurve::Line { a: [0.0, 0.0], b: [20.0, 0.0] }, [[0.0, 0.0], [20.0, 0.0]]),
        e(FlatCurve::Arc { c: [20.0, 5.0], r: 5.0, lo: -std::f64::consts::FRAC_PI_2, span: std::f64::consts::FRAC_PI_2 }, [[20.0, 0.0], [25.0, 5.0]]),
        e(FlatCurve::Line { a: [25.0, 5.0], b: [25.0, 15.0] }, [[25.0, 5.0], [25.0, 15.0]]),
    ]
}

fn feed(a: [f64; 3], b: [f64; 3]) -> Move {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Move::new(MoveKind::Feed, p(a), p(b), Some(500.0))
}

/// Down at the start, along the three edges at `z`, and up again; `dx`, `dy`
/// shift the whole ride.
fn ring(z: f64, dx: f64, dy: f64) -> Vec<Move> {
    let at = |x: f64, y: f64, z: f64| [x + dx, y + dy, z];
    vec![
        Move { kind: MoveKind::Rapid, feed: None, ..feed([-50.0, 3.0, 30.0], at(0.0, 0.0, 30.0)) },
        Move { kind: MoveKind::Plunge, ..feed(at(0.0, 0.0, 30.0), at(0.0, 0.0, z)) },
        feed(at(0.0, 0.0, z), at(20.0, 0.0, z)),
        feed(at(20.0, 0.0, z), at(25.0, 5.0, z)).with_arc(Point2::new(20.0 + dx, 5.0 + dy), true),
        feed(at(25.0, 5.0, z), at(25.0, 15.0, z)),
        Move { kind: MoveKind::Rapid, feed: None, ..feed(at(25.0, 15.0, z), at(25.0, 15.0, 30.0)) },
    ]
}

fn chamfer(moves: Vec<Move>) -> Result<f64, &'static str> {
    ride(&Toolpath::new(moves), &edges(), TOP, Some(1.0), MM)
}

#[test]
fn a_ride_on_the_edges_is_proved_with_every_share_of_the_budget_counted() {
    let left = chamfer(ring(9.0, 0.0, 0.0)).expect("proved");
    // 0.010 less the gap 0.001 and the arc word's 6 half digits.
    assert!((left - 0.006).abs() < 1e-6, "{left}");
    let inch = ride(&Toolpath::new(ring(9.0, 0.0, 0.0)), &edges(), TOP, Some(1.0), 0.000_05 * 25.4).expect("proved in inch");
    assert!((inch - (0.009 - 6.0 * 0.001_27)).abs() < 1e-6, "{inch}");
}

#[test]
fn a_ride_twenty_microns_beside_the_edge_is_convicted() {
    for (dx, dy) in [(0.02, 0.0), (0.0, 0.02), (-0.02, 0.0), (0.0, -0.02)] {
        assert!(chamfer(ring(9.0, dx, dy)).is_err(), "({dx}, {dy})");
    }
    assert!(chamfer(ring(9.0, 0.002, 0.0)).is_ok(), "inside the budget");
}

#[test]
fn the_other_way_round_and_every_level_of_a_trace_are_judged() {
    let back: Vec<Move> = ring(9.0, 0.0, 0.0)
        .iter()
        .rev()
        .map(|m| Move { from: m.to, to: m.from, arc: m.arc.map(|a| crate::cl::ArcMove { ccw: !a.ccw, ..a }), ..*m })
        .collect();
    assert!(chamfer(back).is_ok());
    let trace = |moves| ride(&Toolpath::new(moves), &edges(), TOP, None, MM);
    let two = |dx| [ring(9.0, 0.0, 0.0), ring(8.0, dx, 0.0)].concat();
    assert!(trace(two(0.0)).is_ok());
    assert!(trace(two(0.02)).is_err(), "the second level is off");
    assert!(trace(ring(10.5, 0.0, 0.0)).is_err(), "a level over the top");
}

#[test]
fn a_ride_at_another_height_is_convicted() {
    assert!(chamfer(ring(9.01, 0.0, 0.0)).is_err());
    assert!(chamfer(ring(8.99, 0.0, 0.0)).is_err());
    // An edge that is not at the height the operation starts from.
    let low: Vec<LevelEdge> = edges().into_iter().map(|e| LevelEdge { z: TOP - 0.02, ..e }).collect();
    assert!(ride(&Toolpath::new(ring(9.0, 0.0, 0.0)), &low, TOP, Some(1.0), MM).is_err());
}

#[test]
fn no_lead_link_or_ramp_is_excused() {
    let with = |at: usize, m: Move| {
        let mut v = ring(9.0, 0.0, 0.0);
        v.insert(at, m);
        v
    };
    assert!(chamfer(with(2, feed([-3.0, -3.0, 9.0], [0.0, 0.0, 9.0]))).is_err(), "a lead-in from the side");
    assert!(chamfer(with(2, feed([-3.0, -3.0, 25.0], [0.0, 0.0, 25.0]))).is_err(), "also high above the part");
    assert!(chamfer(with(2, feed([0.0, 0.0, 12.0], [5.0, 0.0, 9.0]))).is_err(), "a ramp on the edge");
    assert!(chamfer(with(2, feed([5.0, 3.0, 12.0], [5.0, 3.0, 9.0]))).is_err(), "a plunge beside the edge");
    let slope = ride(&Toolpath::new(with(2, feed([0.0, 0.0, 9.5], [5.0, 0.0, 9.0]))), &edges(), TOP, None, MM);
    assert!(slope.is_err(), "a ramp of a Trace, under the top and on the edge");
    let helix = feed([20.0, 0.0, 9.0], [25.0, 5.0, 8.0]).with_arc(Point2::new(20.0, 5.0), true);
    assert!(chamfer(with(4, helix)).is_err(), "a helix over the arc edge");
}

#[test]
fn an_arc_the_wrong_way_or_about_another_centre_is_convicted() {
    let arc = |c: Point2, ccw: bool| {
        let mut v = ring(9.0, 0.0, 0.0);
        v[3] = feed([20.0, 0.0, 9.0], [25.0, 5.0, 9.0]).with_arc(c, ccw);
        v
    };
    assert!(chamfer(arc(Point2::new(20.0, 5.0), true)).is_ok());
    assert!(chamfer(arc(Point2::new(20.0, 5.0), false)).is_err());
    // Both ends stand right; the belly is 0.03 off.
    assert!(chamfer(arc(Point2::new(19.9, 5.1), true)).is_err());
    let chord = {
        let mut v = ring(9.0, 0.0, 0.0);
        v[3] = feed([20.0, 0.0, 9.0], [25.0, 5.0, 9.0]);
        v
    };
    assert!(chamfer(chord).is_err(), "one chord over the arc");
}

#[test]
fn a_path_with_more_than_moves_is_not_judged() {
    let ok = Toolpath::new(ring(9.0, 0.0, 0.0));
    let judge = |t: &Toolpath| ride(t, &edges(), TOP, Some(1.0), MM);
    assert!(judge(&ok).is_ok());
    assert!(judge(&Toolpath { skipped: 1, ..ok.clone() }).is_err());
    let mut posed = ok.clone();
    posed.moves[2].axis = Some([0.1, 0.0, 0.995]);
    assert!(judge(&posed).is_err());
    let mut turned = ok.clone();
    turned.moves[2].rotary = Some(90.0);
    assert!(judge(&turned).is_err());
    let mut nan = ok.clone();
    nan.moves[2].to.x = f64::NAN;
    assert!(judge(&nan).is_err());
    let only_down = Toolpath::new(ring(9.0, 0.0, 0.0)[..2].to_vec());
    assert!(judge(&only_down).is_err(), "a path that rides nothing proves nothing");
    assert!(judge(&Toolpath::new(Vec::new())).is_err());
}

#[test]
fn an_edge_that_uses_the_budget_up_refuses_the_whole_ride() {
    for gap in [0.0089, 0.009_99, 0.01, 1.0] {
        let mut e = edges();
        e[0].gap = gap;
        assert!(ride(&Toolpath::new(ring(9.0, 0.0, 0.0)), &e, TOP, Some(1.0), MM).is_err(), "gap {gap}");
    }
}
