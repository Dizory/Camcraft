//! #7520: a flat end mill on a LEANING pose is judged on its real shape.
//! Before the fix a leaning move of a flat or bull-nose cutter read "not
//! judged" (the post stayed held, nothing was measured); a ball-only reading
//! could not see the rim of a tilted flat tool at all. Now the rim and the
//! corner are swept against the part; a pose the law cannot judge (an arc,
//! the rotary kinds' radial law) still says so by name and holds the post.
//!
//! Provenance: a flat disc of radius R whose axis leans by `t` from the
//! vertical dips R*sin(t) below its centre (elementary geometry); our own
//! fixtures (the plate of `envelope_unjudged`).
//!
//! Gate map (#7520): covers camcraft_sim::verify (finish, posed_gouge).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{verify, Cutter, EnvelopeUnjudgedWhy, Mode, ToolGeom, VerifyContext, Warning};

const R: f64 = 3.0;
const HALF: f64 = 15.0;
const TILT_DEG: f64 = 30.0;

/// A flat plate, top at Z 0.
fn plate() -> Vec<Triangle> {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    vec![
        Triangle::new(p(-HALF, -HALF), p(HALF, -HALF), p(HALF, HALF)),
        Triangle::new(p(-HALF, -HALF), p(HALF, HALF), p(-HALF, HALF)),
    ]
}

fn region() -> Region {
    let l = Loop::new(vec![
        Point2::new(-HALF, -HALF),
        Point2::new(HALF, -HALF),
        Point2::new(HALF, HALF),
        Point2::new(-HALF, HALF),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

/// A rapid in, a plunge to the face (move 2, the first cut) and two feeds
/// along X, every move holding the axis leaned `TILT_DEG` about X, the tip
/// at height `z`.
fn leaning_path(z: f64) -> Toolpath {
    let t = TILT_DEG.to_radians();
    let a = Some([0.0, t.sin(), t.cos()]);
    let (x0, y) = (-10.0, -5.0);
    let at = |x: f64, z: f64| Point3::new(x, y, z);
    let mut moves = vec![
        Move::new(MoveKind::Rapid, at(x0, 25.0), at(x0, 25.0), None),
        Move::new(MoveKind::Rapid, at(x0, 25.0), at(x0, 2.0), None),
        Move::new(MoveKind::Plunge, at(x0, 2.0), at(x0, z), Some(300.0)),
        Move::new(MoveKind::Feed, at(x0, z), at(x0 + 4.0, z), Some(1200.0)),
        Move::new(MoveKind::Feed, at(x0 + 4.0, z), at(x0 + 8.0, z), Some(1200.0)),
    ];
    for m in &mut moves {
        m.axis = a;
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 }
}

fn judge(path: &Toolpath, mode: Mode, corner_r: f64) -> Vec<Warning> {
    let wall = region();
    let facets = plate();
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 15.0, shank_radius: R, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 };
    let cx = VerifyContext {
        region: &wall,
        model: Some(&facets),
        tool: &tool,
        mode,
        stock_top_z: 0.0,
        clearance_z: 25.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: Some(0.05),
        cutter: Some(Cutter { corner_r, ..Cutter::flat(&tool) }),
        ..Default::default()
    };
    verify(path, &cx)
}

fn gouges(w: &[Warning]) -> bool {
    w.iter().any(|w| matches!(w, Warning::Gouge { .. }))
}

fn unjudged(w: &[Warning]) -> Vec<EnvelopeUnjudgedWhy> {
    w.iter()
        .filter_map(|w| match w {
            Warning::EnvelopeUnjudged { why, .. } => Some(*why),
            _ => None,
        })
        .collect()
}

/// The rim of the tilted disc stands `R sin(30 deg)` = 1.5 mm under the tip.
const RIM_DIP: f64 = R * 0.5;

#[test]
fn the_rim_of_a_tilted_flat_tool_under_the_face_reads_as_a_gouge() {
    // Tip 0.5 mm over the plate: the rim dips 1.0 mm into it. A ball of the
    // same radius centred R along the axis would stand clear of the plate.
    let warns = judge(&leaning_path(RIM_DIP - 1.0), Mode::Envelope, 0.0);
    assert!(gouges(&warns), "the tilted flat rim cuts the plate: {warns:?}");
    assert!(unjudged(&warns).is_empty(), "the pose is judged now, not skipped: {warns:?}");
}

#[test]
fn the_same_tilted_flat_tool_with_its_rim_on_the_face_is_clean() {
    // Tip R sin(t) over the plate: the rim touches it, no more.
    let warns = judge(&leaning_path(RIM_DIP), Mode::Envelope, 0.0);
    assert!(!gouges(&warns), "a rim on the face is no gouge: {warns:?}");
    assert!(unjudged(&warns).is_empty(), "{warns:?}");
}

#[test]
fn a_bull_nose_rim_is_read_on_its_corner_radius() {
    // The corner radius rounds the rim: with corner 1.0 the lowest point of
    // the tilted nose stands less than 1.5 under the tip, so the tip that
    // gouges a square end clears a rounded one, and 1.0 mm under still cuts.
    let rounded = judge(&leaning_path(RIM_DIP - 0.2), Mode::Envelope, 1.0);
    assert!(!gouges(&rounded), "a rounded corner stands higher than the square rim: {rounded:?}");
    let deep = judge(&leaning_path(RIM_DIP - 1.5), Mode::Envelope, 1.0);
    assert!(gouges(&deep), "{deep:?}");
}

#[test]
fn a_leaning_arc_reads_not_judged_and_holds_the_post() {
    let mut path = leaning_path(RIM_DIP);
    path.moves[3].arc = Some(camcraft_sim::cl::ArcMove::xy(Point2::new(-8.0, -5.0), true));
    let warns = judge(&path, Mode::Envelope, 0.0);
    assert_eq!(unjudged(&warns), [EnvelopeUnjudgedWhy::Unjudgeable], "{warns:?}");
    assert!(warns.iter().any(|w| w.blocks_post()), "{warns:?}");
}

#[test]
fn a_flat_tool_under_the_rotary_radial_law_reads_not_judged_not_as_a_ball() {
    // The rotary kinds' radial law measures a ball; read as one, a flat
    // tool's rim would pass unseen. It is said by name and the post held.
    let warns = judge(&leaning_path(RIM_DIP - 1.0), Mode::Rotary, 0.0);
    assert_eq!(unjudged(&warns), [EnvelopeUnjudgedWhy::Unjudgeable], "{warns:?}");
    assert!(warns.iter().any(|w| w.blocks_post()), "{warns:?}");
}
