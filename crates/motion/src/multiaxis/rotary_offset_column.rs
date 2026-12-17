//! The tool column Rotary Offset's world proof sweeps above the ball
//! (#7479 slice B): the real tool, band by band along its axis from the
//! tip. Up to the flute length it is the ball's radius. From there up it
//! is the shank's radius. Where the tool states a holder, the holder's
//! radius takes over above the shank's length. The topmost band runs on
//! (the spindle side is read as at least that wide). A tool with no
//! shank diameter keeps the flute band to the holder, and one with no
//! holder keeps its shank all the way up. The column is read out to the
//! clearance radius the rapids ride on: the part lies inside it, so a
//! band that starts past it (a long tool's holder) cannot reach the part.
//!
//! Each band is swept along a move as a ruled quad between the band's
//! two ends at the move's sub-chord joints. Read as its two triangles,
//! every point of the quad is within `|T| / 4` of them (`T = q0 - q1 +
//! q2 - q3`: the ruled point less the triangle's at the same parameters
//! is `v (1 - u) T`). The pose blend adds its drift over the band's
//! reach. A piece that fails only by those allowances is read again in
//! halves.
//!
//! Provenance: segment and triangle distances (Ericson, "Real-Time
//! Collision Detection" 5.1) and the bilinear patch's own algebra; our
//! own composition. No vendor material.

use crate::finishing3d::seg_tri;
use crate::geometry::{Point3, Triangle};
use crate::tools::Tool;

use super::axis::Axis;
use super::rotary_flow_guard_sweep::{axis_drift, pose_at};
use super::rotary_flow_pass::TOUCH;

/// How many times a piece failed only by its allowances is halved.
const SPLITS: u32 = 8;

/// One band of the tool: from `from` mm above the tip (along its axis)
/// up to the next band, `radius` wide, named in a refusal.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    from: f64,
    radius: f64,
    name: &'static str,
}

/// The tool's body above the ball, as Rotary Offset's world proof reads
/// it (see the module).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolColumn {
    bands: Vec<Band>,
}

impl ToolColumn {
    /// A bare ball of radius `r` on a shank as wide as itself, all the
    /// way up: what a caller that names no tool is read with.
    #[must_use]
    pub fn ball(r: f64) -> Self {
        ToolColumn { bands: vec![Band { from: 0.0, radius: r, name: "the tool above the ball" }] }
    }

    /// The column of `tool`: its ball to the flute length, its shank,
    /// and its holder where it states one.
    #[must_use]
    pub fn of(tool: &Tool) -> Self {
        let given = |v: f64| v.is_finite() && v > 0.0;
        let mut bands = vec![Band { from: 0.0, radius: 0.5 * tool.diameter, name: "the flutes above the ball" }];
        let mut at = if given(tool.flute_len) { tool.flute_len } else { 0.0 };
        if given(tool.shank_d) {
            bands.push(Band { from: at, radius: 0.5 * tool.shank_d, name: "the shank" });
        }
        if given(tool.shank_len) {
            at += tool.shank_len;
        }
        if given(tool.holder_d) {
            bands.push(Band { from: at, radius: 0.5 * tool.holder_d, name: "the holder" });
        }
        ToolColumn { bands }
    }
}

/// What the column is read against on one move: the ball centre and pose
/// at a fraction of it, the clearance radius (of the ball centre), the
/// axis, the ball radius and the move's float and chord allowance.
pub(super) struct Reach<'a> {
    pub at: &'a dyn Fn(f64) -> Option<Point3>,
    pub poses: ([f64; 3], [f64; 3]),
    pub clear: f64,
    pub ax: &'a Axis,
    pub r: f64,
    pub slack: f64,
}

impl ToolColumn {
    /// The worst margin of the column over the fraction `ta..tb` of the
    /// move, and the band it is on; negative inside that band's radius.
    pub(super) fn worst(&self, m: &Reach, (ta, tb): (f64, f64), facets: &[Triangle], boxes: &[[f64; 6]]) -> (f64, &'static str) {
        let mut worst = (f64::INFINITY, "");
        for (i, b) in self.bands.iter().enumerate() {
            let top = self.bands.get(i + 1).map_or(f64::INFINITY, |n| n.from);
            let got = band(m, (b.from, top, b.radius), (ta, tb), SPLITS, facets, boxes);
            if got.is_nan() {
                return (f64::NAN, b.name);
            }
            if got < worst.0 {
                worst = (got, b.name);
            }
        }
        worst
    }
}

/// One band (`from`..`top` above the tip, `radius` wide) over `ta..tb`.
fn band(m: &Reach, (from, top, radius): (f64, f64, f64), (ta, tb): (f64, f64), depth: u32, facets: &[Triangle], boxes: &[[f64; 6]]) -> f64 {
    let (p0, p1) = m.poses;
    let (Some(pa), Some(pb)) = (pose_at(p0, p1, ta), pose_at(p0, p1, tb)) else { return f64::NAN };
    let (Some(ca), Some(cb)) = ((m.at)(ta), (m.at)(tb)) else { return f64::NAN };
    // Heights along the pose from the ball centre (one radius above the
    // tip), out to the clearance radius from the piece's lowest point.
    let reach = (m.clear - low(ca, cb, m.ax)).max(0.0);
    let (s0, s1) = ((from - m.r).max(0.0), (top - m.r).min(reach));
    if s1 <= s0 {
        return f64::INFINITY;
    }
    let q = [along(ca, pa, s0), along(cb, pb, s0), along(cb, pb, s1), along(ca, pa, s1)];
    let allow = axis_drift(pa, pb, m.r + s1) + ruled_gap(q);
    let base = radius - TOUCH - m.slack;
    let got = quad_clearance(q, facets, boxes, base + allow + 1e-6);
    let margin = got - base - allow;
    if !(margin < 0.0 && got >= base - allow && depth > 0) {
        return margin;
    }
    let mid = 0.5 * (ta + tb);
    let half = |t: (f64, f64)| band(m, (from, top, radius), t, depth - 1, facets, boxes);
    half((ta, mid)).min(half((mid, tb)))
}

/// How far the ruled quad `q` (its rows the linear blend of the edges
/// q0 q3 and q1 q2) can stand off its triangles q0 q1 q2 and q0 q2 q3:
/// `|T| / 4`, `T = q0 - q1 + q2 - q3` (see the module).
pub(super) fn ruled_gap(q: [Point3; 4]) -> f64 {
    0.25 * len(Point3::new(q[0].x - q[1].x + q[2].x - q[3].x, q[0].y - q[1].y + q[2].y - q[3].y, q[0].z - q[1].z + q[2].z - q[3].z))
}

fn along(a: Point3, d: [f64; 3], t: f64) -> Point3 {
    Point3::new(a.x + d[0] * t, a.y + d[1] * t, a.z + d[2] * t)
}

/// `q` less its run along the axis: its offset from the axis line.
pub(super) fn flat(q: Point3, ax: &Axis) -> Point3 {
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

pub(super) fn len(v: Point3) -> f64 {
    v.dot(v).sqrt()
}

/// The smallest distance from the quad `q` (as the two triangles q0 q1
/// q2 and q0 q2 q3) to the facets whose boxes come within `reach`:
/// between two triangles it is that of an edge of one to the other (zero
/// when they cross). Infinite in empty air; non-finite input reads 0.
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
