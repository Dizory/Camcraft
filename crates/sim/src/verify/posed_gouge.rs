//! The gouge read of a flat or bull-nose cutter on a LEANING move (#7520):
//! law (f) measures an upright straight cut with the solid sweep of the
//! real cutter; a multi-axis path holds poses that lean, and a tilted
//! flat tool stands on its RIM and its CORNER, which a ball's sphere
//! never shows. Each leaning move is cut into intervals along its tip
//! line; each interval takes the pose at its middle and sweeps the
//! cutter's real atoms through it. The pose of an interval stands no
//! more than `reach * swing` off the pose it stands for, so the
//! interval count keeps that under half the allowance. A move that
//! needs more intervals than [`MAX_STEPS`], or that is not straight and
//! finite, is not judged, and the caller says so by name (the post stays
//! held): never a pass.
//!
//! Provenance: swept-volume sampling of a rotating tool is textbook
//! (Ericson, "Real-Time Collision Detection", public material); our own
//! composition of `midpose` poses and the solid sweep. No vendor source.

use super::midpose::Pose;
use super::probe::{Atom, Frame};
use super::solid_index::SolidIndex;
use super::warning::EnvelopeUnjudgedWhy;

use crate::cl::{normalize_axis, Move};
use crate::geometry::Point3;

/// The most intervals one leaning move may be cut into.
const MAX_STEPS: usize = 4096;
/// The longest tip travel of one interval, mm.
const STEP: f64 = 2.0;

fn pose_of(p: Pose) -> Option<[f64; 3]> {
    normalize_axis(p.unwrap_or([0.0, 0.0, 1.0]))
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> Option<[f64; 3]> {
    normalize_axis([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t])
}

/// Does the cutter (`atoms`, from its tip) gouge the solid over the
/// straight move `m` that turns from pose `from` to pose `to`, past
/// `allow`? `Err` when the move cannot be judged.
pub(super) fn leaning_hits(
    model: &mut SolidIndex,
    m: &Move,
    from: Pose,
    to: Pose,
    atoms: &[Atom],
    allow: f64,
) -> Result<bool, EnvelopeUnjudgedWhy> {
    let (Some(a0), Some(a1)) = (pose_of(from), pose_of(to)) else {
        return Err(EnvelopeUnjudgedWhy::Unjudgeable);
    };
    // The reach of the stack: the farthest point of any atom from the tip.
    let reach = atoms.iter().map(|a| a.z1.hypot(a.rho_max())).fold(0.0, f64::max);
    let travel = (m.to - m.from).dot(m.to - m.from).sqrt();
    let turn = (a0[0] * a1[0] + a0[1] * a1[1] + a0[2] * a1[2]).clamp(-1.0, 1.0).acos();
    if !(reach.is_finite() && travel.is_finite() && turn.is_finite() && allow.is_finite() && allow > 0.0) {
        return Err(EnvelopeUnjudgedWhy::Unjudgeable);
    }
    let by_travel = (travel / STEP).ceil();
    // The pose of an interval stands `turn / (2 n)` off its ends at most.
    let by_turn = (reach * turn / allow).ceil();
    let n = by_travel.max(by_turn).max(1.0);
    if n > MAX_STEPS as f64 {
        return Err(EnvelopeUnjudgedWhy::Unjudgeable);
    }
    let n = n as usize;
    let at = |t: f64| {
        Point3::new(
            m.from.x + (m.to.x - m.from.x) * t,
            m.from.y + (m.to.y - m.from.y) * t,
            m.from.z + (m.to.z - m.from.z) * t,
        )
    };
    for i in 0..n {
        let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let Some(mid) = lerp(a0, a1, (t0 + t1) * 0.5) else {
            return Err(EnvelopeUnjudgedWhy::Unjudgeable);
        };
        let (p0, p1) = (at(t0), at(t1));
        let frame = Frame::new(p0, Some(mid));
        if model.hits(&frame, frame.local(p1), atoms, allow, 0.0, &[], &[], false, &[]) {
            return Ok(true);
        }
    }
    Ok(false)
}
