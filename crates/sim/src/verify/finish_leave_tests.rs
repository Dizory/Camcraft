//! #7409: law (f) on a rotary ball program that keeps a radial allowance
//! (`VerifyContext::ball_leave`) judges the part grown by it: a ball
//! inside the allowance is an envelope gouge of the op, a ball on the
//! offset skin is clean, and with no allowance the bare part is judged as
//! before. Provenance: our own fixture.

use super::finish::finish_envelope;
use super::types::{Mode, VerifyContext, Warning};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::tools::ToolGeom;

const BALL: ToolGeom = ToolGeom {
    radius: 3.0,
    nose_radius: 0.0,
    flute_len: 10.0,
    shank_radius: 3.0,
    shank_len: 0.0,
    holder_radius: 15.0,
    holder_len: 30.0,
};

/// The envelope gouge law (f) reads for one upright pass `h` over a
/// flat plate, with the op's allowance `leave`.
fn gouge(h: f64, leave: f64) -> f64 {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let plate = [Triangle::new(p(-20.0, -20.0), p(20.0, -20.0), p(20.0, 20.0)), Triangle::new(p(-20.0, -20.0), p(20.0, 20.0), p(-20.0, 20.0))];
    let path = Toolpath::new(vec![Move::new(MoveKind::Feed, Point3::new(-10.0, 0.0, h), Point3::new(10.0, 0.0, h), Some(500.0))]);
    let cx = VerifyContext {
        model: Some(&plate),
        tool: &BALL,
        mode: Mode::Rotary,
        finish_tol: Some(0.05),
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ball_leave: leave,
        ..Default::default()
    };
    let mut w = Vec::new();
    finish_envelope(&path, &cx, 0.01, &mut w);
    w.iter()
        .filter_map(|x| match x {
            Warning::Envelope { gouge_mm, .. } => Some(*gouge_mm),
            _ => None,
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_ball_inside_the_allowance_is_an_envelope_gouge_of_the_op() {
    assert!((gouge(0.2, 0.5) - 0.3).abs() < 1e-6, "{}", gouge(0.2, 0.5));
    assert!(gouge(0.5, 0.5) <= 1e-9, "the offset skin is clean");
    assert!(gouge(0.2, 0.0) <= 1e-9, "no allowance: the bare part, clear");
}

#[test]
fn the_grown_part_is_judged_only_for_a_rotary_ball_finish_with_an_allowance() {
    let plate = [Triangle::new(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0))];
    let cx = |mode, leave, model: bool, tol: Option<f64>| VerifyContext {
        model: model.then_some(&plate[..]),
        tool: &BALL,
        mode,
        finish_tol: tol,
        ball_leave: leave,
        ..Default::default()
    };
    assert_eq!(super::rotary_ball_leave(&cx(Mode::Rotary, 0.5, true, Some(0.05))), Some(0.5));
    assert_eq!(super::rotary_ball_leave(&cx(Mode::Rotary, 0.0, true, Some(0.05))), None, "no allowance: the bare part");
    assert_eq!(super::rotary_ball_leave(&cx(Mode::Envelope, 0.5, true, Some(0.05))), None, "the rotary programs only");
    assert_eq!(super::rotary_ball_leave(&cx(Mode::Rotary, 0.5, false, Some(0.05))), None, "law (f) needs the part");
    assert_eq!(super::rotary_ball_leave(&cx(Mode::Rotary, 0.5, true, None)), None, "and a finish budget");
}
