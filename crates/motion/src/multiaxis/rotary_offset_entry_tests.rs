//! #7479 slice B: the world proof of the level entries and lead-outs.

use super::prove;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::multiaxis::axis::Axis;

const R: f64 = 1.0;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The standing Z axis; poses radial along +X (tip at x, centre x + R).
fn ax() -> Axis {
    Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(0.0, 0.0, 1.0) }
}

fn mv(kind: MoveKind, from: Point3, to: Point3) -> Move {
    Move::new(kind, from, to, (kind != MoveKind::Rapid).then_some(100.0)).with_axis([1.0, 0.0, 0.0])
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath { moves, ..Toolpath::default() }
}

/// A rapid out at the clearance tip radius 10, then a descent from 10 to
/// 4 (tips) that also moves along the axis by `dz`.
fn descent(dz: f64) -> Toolpath {
    path(vec![
        mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0)),
        mv(MoveKind::Feed, p3(10.0, 0.0, 0.0), p3(4.0, 0.0, dz)),
    ])
}

/// A facet plane across the axis at station z, spanning x 0..20.
fn wall(z: f64) -> Vec<Triangle> {
    vec![
        Triangle::new(p3(0.0, -5.0, z), p3(20.0, -5.0, z), p3(20.0, 5.0, z)),
        Triangle::new(p3(0.0, -5.0, z), p3(20.0, 5.0, z), p3(0.0, 5.0, z)),
    ]
}

#[test]
fn a_descent_clear_of_the_part_is_proved() {
    assert_eq!(prove(&descent(0.0), &ax(), &wall(3.0), R), Ok(()));
}

#[test]
fn a_descent_that_brushes_the_part_is_refused_by_its_level() {
    // The ball sweeps within 0.5 mm of the wall at station 1.5.
    let why = prove(&descent(1.0), &ax(), &wall(1.5), R).expect_err("inside the ball");
    assert!(why.contains("level radius 4.000 mm") && why.contains("move 2") && why.contains("inside its"), "{why}");
}

#[test]
fn a_rise_past_the_clearance_radius_is_refused() {
    let p = path(vec![
        mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0)),
        mv(MoveKind::Feed, p3(10.0, 0.0, 0.0), p3(12.0, 0.0, 0.0)),
    ]);
    let why = prove(&p, &ax(), &[], R).expect_err("over the rapids cylinder");
    assert!(why.contains("clearance radius"), "{why}");
}

#[test]
fn a_cut_on_its_level_is_not_read() {
    // A move that keeps its radius is the ladder's cut, never this proof's.
    let p = path(vec![
        mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0)),
        mv(MoveKind::Feed, p3(4.0, 0.0, 0.0), p3(4.0, 0.0, 5.0)),
    ]);
    assert_eq!(prove(&p, &ax(), &wall(2.0), R), Ok(()));
}
