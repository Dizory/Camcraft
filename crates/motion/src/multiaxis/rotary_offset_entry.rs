//! Rotary Offset's level entries and lead-outs, proved in the posed
//! program (#7479 slice B). The wrap ladder proves each entry and each
//! lead-out on the developed sheet by the pocket's own laws; this is the
//! world's own check on top. Every cut move whose ball centre leaves its
//! level radius (a descent onto a level, a lead-out off it, a stand-in
//! dive, a restart) is read:
//! - it must stay at or under the clearance radius the rapids ride on;
//! - the ball, swept by the Rotary Flow guard's exact segment distance,
//!   must keep its radius off the model;
//! - the shank column above it, along the pose the tool holds, out to the
//!   clearance radius and taken at the ball's radius, must keep off the
//!   model too (the read #6762's Guided leads make). A holder wider than
//!   the ball is not modelled here: the op carries no holder.
//!
//! Each read move is allowed its own chord's sagitta about the axis (at
//! most `ARC_FIT_TOL`): the wrap exit lays every wrap line as such chords,
//! and every cut of the ladder carries the same.
//!
//! A move is left unread only when it and every move since the last read
//! one stay within [`ON_LEVEL`] of one radius - on its level, the
//! ladder's own cut. Rapids are not read: a rapid lifts radially from
//! where the last cut left the ball (any touch there is that cut's), rides
//! the clearance cylinder, or drops to the plunge height above the next
//! descent's start, on a plane the level above cleared - the ladder's own
//! law, which an entry does not change. The proof is against the model:
//! the stock an entry cuts is the entry's job, judged by `audit_bar` (a
//! plunge into solid, for a tool that does not cut at its centre).
//!
//! A program that fails is not posted with its entries: the ladder runs
//! again with today's plunge and straight lift, that program is proved
//! by the same read, and it is posted with a note naming where and why;
//! if it fails too, the op is refused naming both. With the plunge
//! and the straight lift asked, nothing here runs - the program is
//! today's, bit for bit.
//!
//! Provenance: the swept-ball clearance of `rotary_flow_guard` (Ericson,
//! "Real-Time Collision Detection" 5.1, segment and triangle distances);
//! our own composition. No vendor material.

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};
use crate::machining3d::{Entry3D, Pocket3DParams};

use crate::finishing3d::seg_tri;

use super::axis::Axis;
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_guard_sweep::{axis_drift, center, pose_at};
use super::rotary_flow_pass::TOUCH;
use super::rotary_flow_probe::boxes_of;

/// A pose-less move's pose: world up (`retip::tip_of`'s own fallback).
const UP: [f64; 3] = [0.0, 0.0, 1.0];
/// A run of moves whose centres all stay within this of one radius - the
/// radius the run started on - is on its level (float noise on a constant
/// radius is ~1e-15). The run, not each move: a long flat leg split into
/// thousands of pieces leaves it however small each piece is.
const ON_LEVEL: f64 = 1e-6;
/// The most axis drift one proved sub-chord may carry (mm).
const DRIFT: f64 = 1e-8;
/// The sub-chords one move is read on, at most.
const MAX_PIECES: f64 = 4096.0;
/// How many times a shank piece failed only by its allowances is halved.
const SPLITS: u32 = 8;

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
/// module); on a failure, run it again plain, prove that too and say why
/// - or refuse, naming both, when the plain program fails as well.
pub(super) fn guarded(
    facets: &[Triangle],
    p: &Pocket3DParams,
    run: impl Fn(&Pocket3DParams) -> Result<(Toolpath, Axis), GenError>,
) -> Result<Toolpath, GenError> {
    if !asked(p) {
        return run(p).map(|(path, _)| path);
    }
    let r = 0.5 * p.tool_diameter;
    let (path, ax) = run(p)?;
    let Err(why) = prove(&path, &ax, facets, r) else {
        return Ok(path);
    };
    let (mut plain_path, plain_ax) = run(&plain(p))?;
    if let Err(also) = prove(&plain_path, &plain_ax, facets, r) {
        return Err(GenError::Invalid(format!(
            "Rotary Offset: the entries were refused ({why}), and the plunge and straight lift too ({also})"
        )));
    }
    plain_path.notes.push(format!(
        "Rotary Offset: {why} - every level plunges and lifts straight instead"
    ));
    Ok(plain_path)
}

/// The radius of `q` about the axis.
fn radius(q: Point3, ax: &Axis) -> f64 {
    len(flat(q, ax))
}

/// Prove every move of `path` that leaves its level (see the module).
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
    // The radius the last read move (or the first unread one) left.
    let mut anchor: Option<f64> = None;
    for (i, m) in path.moves.iter().enumerate() {
        let p1 = m.axis.or(prev).unwrap_or(UP);
        let p0 = prev.unwrap_or(p1);
        prev = Some(p1);
        let (c0, c1) = (center(m.from, p0, r), center(m.to, p1, r));
        let (r0, r1) = (radius(c0, ax), radius(c1, ax));
        // Rapids are not read (see the module); the run goes on from where
        // one ends.
        if m.kind == MoveKind::Rapid {
            anchor = Some(r1);
            continue;
        }
        // A move that starts off the run's radius (a jump) starts a run.
        let base = match anchor {
            Some(a) if (r0 - a).abs() <= ON_LEVEL => a,
            _ => r0,
        };
        anchor = Some(base);
        if (r1 - base).abs() <= ON_LEVEL {
            continue;
        }
        anchor = Some(r1);
        let level = r0.min(r1) - r;
        let n = i + 1;
        if r0.max(r1) > clear + ON_LEVEL {
            return Err(format!(
                "the move {n} at level radius {level:.3} mm rises past the {:.3} mm clearance radius",
                clear - r
            ));
        }
        if m.arc.is_some() {
            return Err(format!("the move {n} at level radius {level:.3} mm is an arc the posed program never holds"));
        }
        let read = Read { from: m.from, to: m.to, poses: (p0, p1), clear, ax, sag: sag(c0, c1, ax) };
        let (ball, shank) = sweep(read, facets, &boxes, r);
        if ball.is_nan() || ball < 0.0 {
            return Err(format!(
                "the entry or lead-out at level radius {level:.3} mm (move {n}) sweeps the ball {:.4} mm inside its {r:.3} mm radius of the part",
                -ball.min(0.0)
            ));
        }
        if shank.is_nan() || shank < 0.0 {
            return Err(format!(
                "the entry or lead-out at level radius {level:.3} mm (move {n}) sweeps the shank above the ball {:.4} mm inside its {r:.3} mm radius of the part",
                -shank.min(0.0)
            ));
        }
    }
    Ok(())
}

/// One move to read: its tips, the poses it blends, the clearance radius
/// (ball centre) its shank column runs out to, the axis.
struct Read<'a> {
    from: Point3,
    to: Point3,
    poses: ([f64; 3], [f64; 3]),
    clear: f64,
    ax: &'a Axis,
    sag: f64,
}

impl Read<'_> {
    /// The tip at fraction `t` of the move.
    fn tip(&self, t: f64) -> Point3 {
        let (a, b) = (self.from, self.to);
        Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
    }
}

/// The chord allowance of a move: the posted program lays every wrap
/// line as chords of the circle about the axis, each within
/// [`ARC_FIT_TOL`] of sagitta (`wrap_exit`'s law, the one every cut of
/// the ladder carries), so a chord from `c0` to `c1` may dip toward the
/// axis by its own sagitta `rc (1 - cos(dtheta / 2))` - and by no more
/// than that law's tolerance. A move that keeps its azimuth carries none.
fn sag(c0: Point3, c1: Point3, ax: &Axis) -> f64 {
    let (w0, w1) = (flat(c0, ax), flat(c1, ax));
    let (l0, l1) = (len(w0), len(w1));
    if !(l0 > 0.0 && l1 > 0.0) {
        return 0.0;
    }
    let turn = (w0.dot(w1) / (l0 * l1)).clamp(-1.0, 1.0).acos();
    let got = l0.max(l1) * (1.0 - (0.5 * turn).cos());
    if got.is_finite() { got.min(ARC_FIT_TOL) } else { 0.0 }
}

fn along(a: Point3, d: [f64; 3], t: f64) -> Point3 {
    Point3::new(a.x + d[0] * t, a.y + d[1] * t, a.z + d[2] * t)
}

/// The swept-ball and swept-shank margins of one straight move whose pose
/// blends `p0` into `p1`: the guard's own law, read on sub-chords exact at
/// their joints (the tip on the line, the pose the controller's blend
/// there), so each piece's axis drift stays under [`DRIFT`] - a whole
/// chord's bound is direction-blind and would refuse a ball tangent to an
/// end face the pose never turns toward. Negative inside the ball radius.
fn sweep(m: Read, facets: &[Triangle], boxes: &[[f64; 6]], r: f64) -> (f64, f64) {
    let (p0, p1) = m.poses;
    // Drift grows with the square of the turn: n pieces cut it n^2-fold.
    let whole = axis_drift(p0, p1, r);
    let n = if whole <= DRIFT { 1.0 } else { (whole / DRIFT).sqrt().ceil().min(MAX_PIECES) };
    let (mut ball, mut shank) = (f64::INFINITY, f64::INFINITY);
    for j in 0..n as usize {
        let (ta, tb) = (j as f64 / n, (j as f64 + 1.0) / n);
        // A half-turn blend pivots the centre through the tip: unproved.
        let (Some(pa), Some(pb)) = (pose_at(p0, p1, ta), pose_at(p0, p1, tb)) else { return (f64::NAN, f64::NAN) };
        let (ca, cb) = (center(m.tip(ta), pa, r), center(m.tip(tb), pb, r));
        let need = r - TOUCH - m.sag + axis_drift(pa, pb, r);
        ball = ball.min(seg_clearance(ca, cb, facets, boxes, need + 1e-6) - need);
        shank = shank.min(column(&m, (ta, tb), SPLITS, facets, boxes, r));
    }
    (ball, shank)
}

/// The swept-shank margin over the fraction `ta..tb` of the move: the
/// quad from the two centres out along their poses, each as far as the
/// clearance radius is from the piece's lowest point (the chord dips
/// toward the axis between its ends), so the column above every point of
/// the piece is covered. The blended column is a ruled quad; split along
/// its diagonal into two triangles, every point of it stands within
/// `|T| / 4` of them (`T = q0 - q1 + q2 - q3`: the ruled point less the
/// triangle's at the same parameters is `v (1 - u) T`), and the pose
/// blend adds its drift over the column's length. Where only those
/// allowances fail it, the piece is read again in halves, up to `depth`
/// times; a column inside the ball radius by more than them fails at once.
fn column(m: &Read, (ta, tb): (f64, f64), depth: u32, facets: &[Triangle], boxes: &[[f64; 6]], r: f64) -> f64 {
    let (p0, p1) = m.poses;
    let (Some(pa), Some(pb)) = (pose_at(p0, p1, ta), pose_at(p0, p1, tb)) else { return f64::NAN };
    let (ca, cb) = (center(m.tip(ta), pa, r), center(m.tip(tb), pb, r));
    let h = (m.clear - low(ca, cb, m.ax)).max(0.0);
    if h <= 0.0 {
        return f64::INFINITY;
    }
    let (ta_, tb_) = (along(ca, pa, h), along(cb, pb, h));
    let q = [ca, cb, tb_, ta_];
    let allow = axis_drift(pa, pb, r + h) + ruled_gap(q);
    let base = r - TOUCH - m.sag;
    let got = quad_clearance(q, facets, boxes, base + allow + 1e-6);
    let margin = got - base - allow;
    if !(margin < 0.0 && got >= base - allow && depth > 0) {
        return margin;
    }
    let mid = 0.5 * (ta + tb);
    column(m, (ta, mid), depth - 1, facets, boxes, r).min(column(m, (mid, tb), depth - 1, facets, boxes, r))
}

/// How far the ruled quad `q` (its rows the linear blend of the edges
/// q0 q3 and q1 q2) can stand off its triangles q0 q1 q2 and q0 q2 q3:
/// `|T| / 4`, `T = q0 - q1 + q2 - q3` (see [`column`]).
fn ruled_gap(q: [Point3; 4]) -> f64 {
    0.25 * len(Point3::new(q[0].x - q[1].x + q[2].x - q[3].x, q[0].y - q[1].y + q[2].y - q[3].y, q[0].z - q[1].z + q[2].z - q[3].z))
}

/// `q` less its run along the axis: its offset from the axis line.
fn flat(q: Point3, ax: &Axis) -> Point3 {
    let d = q - ax.origin;
    let v = d.dot(ax.dir);
    Point3::new(d.x - ax.dir.x * v, d.y - ax.dir.y * v, d.z - ax.dir.z * v)
}

/// The least radius about the axis along the segment `a -> b`.
fn low(a: Point3, b: Point3, ax: &Axis) -> f64 {
    let (wa, wb) = (flat(a, ax), flat(b, ax));
    let d = wb - wa;
    let dd = d.dot(d);
    let t = if dd > 0.0 { (-wa.dot(d) / dd).clamp(0.0, 1.0) } else { 0.0 };
    len(Point3::new(wa.x + d.x * t, wa.y + d.y * t, wa.z + d.z * t))
}

fn len(v: Point3) -> f64 {
    v.dot(v).sqrt()
}

/// The smallest distance from the planar-or-near quad `q` (as the two
/// triangles q0 q1 q2 and q0 q2 q3) to the facets whose boxes come within
/// `reach`: between two triangles it is that of an edge of one to the
/// other (zero when they cross). Infinite in empty air; non-finite input
/// reads 0.
fn quad_clearance(q: [Point3; 4], facets: &[Triangle], boxes: &[[f64; 6]], reach: f64) -> f64 {
    if !(q.iter().all(|p| p.is_finite()) && reach.is_finite()) {
        return 0.0;
    }
    let lo = |f: fn(&Point3) -> f64| q.iter().map(f).fold(f64::INFINITY, f64::min) - reach;
    let hi = |f: fn(&Point3) -> f64| q.iter().map(f).fold(f64::NEG_INFINITY, f64::max) + reach;
    let (x0, x1, y0, y1, z0, z1) = (lo(|p| p.x), hi(|p| p.x), lo(|p| p.y), hi(|p| p.y), lo(|p| p.z), hi(|p| p.z));
    let halves = [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut best = f64::INFINITY;
    for (f, bx) in facets.iter().zip(boxes) {
        if x1 < bx[0] || x0 > bx[3] || y1 < bx[1] || y0 > bx[4] || z1 < bx[2] || z0 > bx[5] {
            continue;
        }
        for h in &halves {
            for (a, b) in [(h.a, h.b), (h.b, h.c), (h.c, h.a)] {
                best = best.min(seg_tri(a, b, f));
            }
            for (a, b) in [(f.a, f.b), (f.b, f.c), (f.c, f.a)] {
                best = best.min(seg_tri(a, b, h));
            }
        }
    }
    best
}

#[cfg(test)]
#[path = "rotary_offset_entry_tests.rs"]
mod tests;
