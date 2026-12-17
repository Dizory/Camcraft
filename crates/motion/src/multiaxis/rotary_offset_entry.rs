//! Rotary Offset's level entries and lead-outs, proved in the posed
//! program (#7479 slice B). The wrap ladder proves each entry and each
//! lead-out on the developed sheet by the pocket's own laws; this is the
//! world's own check on top: every cut move whose ball centre changes
//! radius about the axis (a descent onto a level, a lead-out off it, a
//! stand-in dive) is swept by the Rotary Flow guard's exact segment
//! distance against the model and must keep the ball off it, and it must
//! stay at or under the clearance radius the rapids ride on. A program
//! that fails is not posted with its entries: the ladder runs again with
//! today's plunge and straight lift, and a note names where and why.
//! With the plunge and the straight lift asked, nothing here runs - the
//! program is today's, bit for bit.
//!
//! Provenance: the swept-ball clearance of `rotary_flow_guard` (Ericson,
//! "Real-Time Collision Detection" 5.1); our own composition. No vendor
//! material.

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::machining3d::{Entry3D, Pocket3DParams};

use super::axis::Axis;
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_guard_sweep::{axis_drift, center, pose_at};
use super::rotary_flow_pass::TOUCH;
use super::rotary_flow_probe::boxes_of;

/// A pose-less move's pose: world up (`retip::tip_of`'s own fallback).
const UP: [f64; 3] = [0.0, 0.0, 1.0];
/// A centre that moves less than this radially is on its level.
const ON_LEVEL: f64 = 1e-6;
/// The most axis drift one proved sub-chord may carry (mm).
const DRIFT: f64 = 1e-8;
/// The sub-chords one move is read on, at most.
const MAX_PIECES: f64 = 4096.0;

/// Is an entry or a lead-out asked - anything but today's plunge and
/// straight lift?
pub(super) fn asked(p: &Pocket3DParams) -> bool {
    p.entry != Entry3D::Plunge
        || p.links.transition.is_some_and(|e| e != Entry3D::Plunge)
        || p.links.approach.level_exit_arc
}

/// Today's params: the plunge at every level, the straight lift.
fn plain(p: &Pocket3DParams) -> Pocket3DParams {
    let mut q = *p;
    q.entry = Entry3D::Plunge;
    if q.links.transition.is_some_and(|e| e != Entry3D::Plunge) {
        q.links.transition = None;
    }
    q.links.approach.level_exit_arc = false;
    q
}

/// Run the ladder `run` (the posed program and the axis it wraps about)
/// under `p`, proving its entries and lead-outs in the world (see the
/// module); on a failure, run it again plain and say why.
pub(super) fn guarded(
    facets: &[Triangle],
    p: &Pocket3DParams,
    run: impl Fn(&Pocket3DParams) -> Result<(Toolpath, Axis), GenError>,
) -> Result<Toolpath, GenError> {
    if !asked(p) {
        return run(p).map(|(path, _)| path);
    }
    let (path, ax) = run(p)?;
    let Err(why) = prove(&path, &ax, facets, 0.5 * p.tool_diameter) else {
        return Ok(path);
    };
    let (mut plain_path, _) = run(&plain(p))?;
    plain_path.notes.push(format!(
        "Rotary Offset: {why} - every level plunges and lifts straight instead"
    ));
    Ok(plain_path)
}

/// The radius of `q` about the axis.
fn radius(q: Point3, ax: &Axis) -> f64 {
    let d = q - ax.origin;
    let v = d.dot(ax.dir);
    let w = Point3::new(d.x - ax.dir.x * v, d.y - ax.dir.y * v, d.z - ax.dir.z * v);
    w.dot(w).sqrt()
}

/// Prove every radius-changing cut move of `path` (see the module).
/// `Err` names the level radius, the move and the reason.
pub(super) fn prove(path: &Toolpath, ax: &Axis, facets: &[Triangle], r: f64) -> Result<(), String> {
    let boxes = boxes_of(facets);
    // The rapids' cylinder: the clearance radius every lift rides to.
    let mut clear = f64::NEG_INFINITY;
    let mut prev: Option<[f64; 3]> = None;
    for m in &path.moves {
        let pose = m.axis.or(prev).unwrap_or(UP);
        if m.kind == MoveKind::Rapid {
            clear = clear.max(radius(center(m.to, pose, r), ax));
        }
        prev = Some(pose);
    }
    let mut prev: Option<[f64; 3]> = None;
    for (i, m) in path.moves.iter().enumerate() {
        let p1 = m.axis.or(prev).unwrap_or(UP);
        let p0 = prev.unwrap_or(p1);
        prev = Some(p1);
        let (c0, c1) = (center(m.from, p0, r), center(m.to, p1, r));
        let (r0, r1) = (radius(c0, ax), radius(c1, ax));
        if m.kind == MoveKind::Rapid || (r1 - r0).abs() <= ON_LEVEL {
            continue;
        }
        let level = r0.min(r1) - r;
        if r0.max(r1) > clear + ON_LEVEL {
            return Err(format!(
                "the move {} at level radius {level:.3} mm rises past the {:.3} mm clearance radius",
                i + 1,
                clear - r
            ));
        }
        if m.arc.is_some() {
            return Err(format!("the move {} at level radius {level:.3} mm is an arc the posed program never holds", i + 1));
        }
        let got = sweep(m.from, m.to, (p0, p1), facets, &boxes, r);
        if got.is_nan() || got < 0.0 {
            return Err(format!(
                "the entry or lead-out at level radius {level:.3} mm (move {}) sweeps the ball {:.4} mm inside its {r:.3} mm radius of the part",
                i + 1,
                -got.min(0.0)
            ));
        }
    }
    Ok(())
}

/// The swept-ball margin of one straight move whose pose blends `p0`
/// into `p1`: the guard's own law, read on sub-chords exact at their
/// joints (the tip on the line, the pose the controller's blend there),
/// so each piece's axis drift stays under [`DRIFT`] - a whole chord's
/// bound is direction-blind and would refuse a ball tangent to an end
/// face the pose never turns toward. Negative inside the ball.
fn sweep(from: Point3, to: Point3, (p0, p1): ([f64; 3], [f64; 3]), facets: &[Triangle], boxes: &[[f64; 6]], r: f64) -> f64 {
    // Drift grows with the square of the turn: n pieces cut it n^2-fold.
    let whole = axis_drift(p0, p1, r);
    let n = if whole <= DRIFT { 1.0 } else { (whole / DRIFT).sqrt().ceil().min(MAX_PIECES) };
    let tip = |t: f64| Point3::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t, from.z + (to.z - from.z) * t);
    let mut worst = f64::INFINITY;
    for j in 0..n as usize {
        let (ta, tb) = (j as f64 / n, (j as f64 + 1.0) / n);
        // A half-turn blend pivots the centre through the tip: unproved.
        let (Some(pa), Some(pb)) = (pose_at(p0, p1, ta), pose_at(p0, p1, tb)) else { return f64::NAN };
        let need = r - TOUCH + axis_drift(pa, pb, r);
        let got = seg_clearance(center(tip(ta), pa, r), center(tip(tb), pb, r), facets, boxes, need + 1e-6);
        worst = worst.min(got - need);
    }
    worst
}

#[cfg(test)]
#[path = "rotary_offset_entry_tests.rs"]
mod tests;
