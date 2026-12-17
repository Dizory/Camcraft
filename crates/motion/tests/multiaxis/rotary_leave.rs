//! #7409: the radial stock to leave's tip law (`multiaxis::lay_down`)
//! and its door (`check_leave`). A grown-ball program moves each tip
//! back along its own pose by the allowance, so the real ball stands on
//! the planned centre; an arc moves whole or is refused, and a broken
//! chain is refused, never bent.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use camcraft_motion::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::Point2;
use camcraft_motion::geometry::Point3;
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{check_leave, lay_down};

fn posed(kind: MoveKind, from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    let mut m = Move::new(kind, from, to, (kind != MoveKind::Rapid).then_some(500.0));
    m.axis = axis;
    m
}

const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

#[test]
fn each_tip_moves_along_its_own_pose_and_the_chain_stays_whole() {
    let (a, b, c) = (Point3::new(0.0, 0.0, 9.0), Point3::new(1.0, 0.0, 6.0), Point3::new(2.0, 6.0, 0.0));
    let mut t = Toolpath::new(vec![
        posed(MoveKind::Rapid, a, a, Some(Z)),
        posed(MoveKind::Feed, a, b, Some(Z)),
        posed(MoveKind::Feed, b, c, Some(Y)),
        // No pose: the upright reading, as `retip::tip_of` places it.
        posed(MoveKind::Feed, c, a, None),
    ]);
    lay_down("Rotary Flow", &mut t, 0.5).expect("a whole chain lays down");
    let m = &t.moves;
    assert_eq!(m[1].to, Point3::new(1.0, 0.0, 6.5));
    assert_eq!(m[2].from, m[1].to, "a start is the end before it");
    assert_eq!(m[2].to, Point3::new(2.0, 6.5, 0.0));
    assert_eq!(m[3].to, Point3::new(0.0, 0.0, 9.5));
    assert_eq!(m[0].from, Point3::new(0.0, 0.0, 9.5), "the first start moves on its own pose");
    assert!(m.windows(2).all(|w| w[1].from == w[0].to));
}

#[test]
fn an_arc_moves_whole_where_its_pose_holds() {
    let (a, b) = (Point3::new(1.0, 0.0, 4.0), Point3::new(0.0, 1.0, 4.0));
    let mut arc = posed(MoveKind::Feed, a, b, Some(Z));
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xz });
    let mut t = Toolpath::new(vec![posed(MoveKind::Feed, a, a, Some(Z)), arc]);
    lay_down("Rotary Flow", &mut t, 0.25).expect("a held pose keeps the arc");
    // XZ stores the centre as (x, z): the shift's z rides it.
    let got = t.moves[1].arc.expect("still an arc").center;
    assert_eq!((got.x, got.y), (0.0, 0.25));
    assert_eq!(t.moves[1].to, Point3::new(0.0, 1.0, 4.25));
}

#[test]
fn an_arc_whose_pose_turns_is_refused_by_name() {
    let (a, b) = (Point3::new(1.0, 0.0, 4.0), Point3::new(0.0, 1.0, 4.0));
    let mut arc = posed(MoveKind::Feed, a, b, Some(Y));
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    let mut t = Toolpath::new(vec![posed(MoveKind::Feed, a, a, Some(Z)), arc]);
    let e = lay_down("Rotary Guided", &mut t, 0.25).expect_err("a turning arc cannot move whole");
    assert!(e.to_string().contains("Rotary Guided: move 1 is an arc whose pose turns"), "{e}");
}

#[test]
fn a_broken_chain_is_refused_by_name() {
    let (a, b) = (Point3::new(0.0, 0.0, 9.0), Point3::new(1.0, 0.0, 6.0));
    let mut t = Toolpath::new(vec![posed(MoveKind::Feed, a, b, Some(Z)), posed(MoveKind::Feed, a, b, Some(Z))]);
    let e = lay_down("Rotary Parallel", &mut t, 0.25).expect_err("a gap has no tip to follow");
    assert!(e.to_string().contains("move 1 does not start where move 0 ends"), "{e}");
}

#[test]
fn the_door_takes_zero_and_more_and_refuses_the_rest() {
    assert!(check_leave("Rotary Flow", 0.0).is_ok());
    assert!(check_leave("Rotary Flow", 0.3).is_ok());
    for bad in [-0.01, f64::NAN, f64::INFINITY] {
        let Err(GenError::Invalid(m)) = check_leave("Rotary Flow", bad) else {
            panic!("{bad} must be refused");
        };
        assert!(m.starts_with("Rotary Flow: the stock to leave must be 0 or more mm"), "{m}");
    }
}
