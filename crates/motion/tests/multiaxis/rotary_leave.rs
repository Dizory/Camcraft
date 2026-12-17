//! #7409: the radial stock to leave's tip law (`multiaxis::lay_down`)
//! and its door (`check_leave`). A grown-ball program moves each tip
//! back along its own pose by the allowance, so the real ball stands on
//! the planned centre; an arc moves whole or is refused, and a broken
//! chain is refused, never bent. Rotary Parallel's leave on a laid
//! stepped bar (a shoulder cone, whose normal is off the radial): 0 is
//! the kind itself, and a stated allowance keeps every swept ball
//! centre `r + s` off the mesh, less the raster's chord budget.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use camcraft_motion::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_sim::stock_sim::dist_seg_tri;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{
    axis, check_leave, lay_down, rotary_parallel_leave, rotary_parallel_over_stated, AxisControl, RadialHeights,
};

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

/// A bar laid on +x, revolved from `(rho, x)` stations: a d4 foot, a
/// shoulder cone down to d2.4, a d2.4 neck.
fn stepped_bar() -> Vec<Triangle> {
    let meridian = [(0.0, 0.0), (2.0, 0.0), (2.0, 6.0), (1.2, 8.5), (1.2, 18.0), (0.0, 18.0)];
    let n = 48usize;
    let v = |j: usize, r: f64, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, xa), (rb, xb)) = (seg[0], seg[1]);
        for j in 0..n {
            let (a1, a2, b1, b2) = (v(j, ra, xa), v(j + 1, ra, xa), v(j, rb, xb), v(j + 1, rb, xb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 2.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 10.0,
        retract_z: None,
        top_z: 3.0,
        bottom_z: -3.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

fn parallel(s: Option<f64>) -> Toolpath {
    let facets = stepped_bar();
    let ax = axis::fit(&facets).expect("the laid bar's axis");
    let (p, c) = (finish(), AxisControl::default());
    match s {
        None => rotary_parallel_over_stated(&facets, None, None, ax, &p, &c, RadialHeights::default()),
        Some(s) => rotary_parallel_leave(&facets, None, None, ax, &p, &c, RadialHeights::default(), s),
    }
    .expect("the laid bar takes passes")
}

#[test]
fn zero_is_rotary_parallel_itself() {
    assert_eq!(parallel(Some(0.0)), parallel(None));
}

/// The nearest each cut move's swept ball centre comes to the mesh.
fn parallel_gaps(path: &Toolpath, facets: &[Triangle], r: f64) -> Vec<f64> {
    let centre = |m: &Move| m.axis.map(|a| Point3::new(m.to.x + a[0] * r, m.to.y + a[1] * r, m.to.z + a[2] * r));
    let mut prev = None;
    let mut gaps = Vec::new();
    for m in &path.moves {
        let c = centre(m);
        if let (Some(a), Some(b), true) = (prev, c, m.kind != MoveKind::Rapid) {
            gaps.push(facets.iter().map(|t| dist_seg_tri(a, b, t)).fold(f64::INFINITY, f64::min));
        }
        prev = c.or(prev);
    }
    gaps
}

#[test]
fn rotary_parallel_keeps_the_allowance_over_the_shoulder() {
    let (facets, r, s) = (stepped_bar(), 1.0, 0.3);
    let min = |g: &[f64]| g.iter().copied().fold(f64::INFINITY, f64::min);
    // The kernel's own floor: the raster's drop rides the facets within
    // its budget, so the bare ball may dip a few microns past r.
    let bare = min(&parallel_gaps(&parallel(None), &facets, r));
    let gaps = parallel_gaps(&parallel(Some(s)), &facets, r);
    let low = min(&gaps);
    assert!(low >= r + s - finish().tolerance, "the swept ball comes {:.4} mm off the bar, inside the allowance", low - r);
    assert!(low - s >= bare - 1e-3, "the allowance adds its whole {s} mm to the kernel's floor: {:.4} vs {:.4}", low - r, bare - r);
    let on = gaps.iter().filter(|g| **g <= r + s + 0.05).count();
    assert!(gaps.len() > 20 && on * 2 > gaps.len(), "{on} of {} cut moves ride the offset skin", gaps.len());
}
