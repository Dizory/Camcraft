//! The silhouette half of the hole-region law (#7027): a coarse loop that
//! dips into an airy hole is not that hole's wall. Split from
//! `hole_openings` along that seam (400-line law). The predicate that
//! decides the hole is airy stays there; this file only moves the loop.
//!
//! Provenance: our own design; elementary circle geometry. No vendor
//! material consulted.

use super::*;
use crate::geo2d::point_segment_distance;

/// Chord sag kept under the tightened gouge floor (#7027). A matched
/// bore rides `tool_r` inside the declared circle, and a file-tolerance
/// model tightens the 0.01 mm gouge floor to 0.005. A chord this close
/// to the circle stays outside that floor.
const DIP_SAG: f64 = 0.002;

/// Replace the parts of `l` that enter an airy hole with that hole's
/// circle (#7027). The silhouette of a coarse counterbore can dent a
/// loop that also traces the stock outside the hole, and a long chord
/// of the same wall sags inside the circle even when its vertices do
/// not. Neither is a wall when the hole is airy: the declared rim is.
/// A vertex in no airy hole stays. The original loop comes back if the
/// sealed one will not build.
pub(super) fn lift_dips(l: &Loop, holes: &[Hole]) -> Loop {
    let mut pts = l.points().to_vec();
    for h in holes {
        pts = seal_hole(&pts, *h);
    }
    Loop::new(pts).unwrap_or_else(|_| l.clone())
}

/// One airy hole: every edge that comes inside the circle is a dip.
/// A run of dips is the wall the mesh drew. It is replaced by the arc
/// of the declared circle from where the run enters to where it leaves,
/// sampled so the new chords stay inside [`DIP_SAG`]. A loop that lies
/// wholly inside is left alone (`opens_under` owns it).
fn seal_hole(pts: &[Point2], h: Hole) -> Vec<Point2> {
    let n = pts.len();
    let (c, r) = (h.xy, h.radius);
    if n < 3 || !r.is_finite() || r <= 1e-6 {
        return pts.to_vec();
    }
    let dip = |i: usize| point_segment_distance(c, pts[i], pts[(i + 1) % n]) < r - 1e-7;
    if (0..n).all(|i| !dip(i)) || (0..n).all(dip) {
        return pts.to_vec();
    }
    // Start on a kept edge so a dip run does not wrap the join.
    // The all-dip case returned above, so a missing edge is a no-op.
    let Some(start) = (0..n).find(|i| !dip(*i)) else {
        return pts.to_vec();
    };
    let mut out = Vec::with_capacity(n);
    let mut k = 0;
    while k < n {
        let i = (start + k) % n;
        if !dip(i) {
            out.push(pts[i]);
            k += 1;
            continue;
        }
        let mut len = 1;
        while k + len < n && dip((start + k + len) % n) {
            len += 1;
        }
        let exit_i = (start + k + len - 1) % n;
        let entry = circle_point(pts[i], pts[(i + 1) % n], c, r, true).unwrap_or(pts[i]);
        let exit = circle_point(pts[exit_i], pts[(exit_i + 1) % n], c, r, false).unwrap_or(pts[(exit_i + 1) % n]);
        let mut via = Vec::new();
        let mut v = (i + 1) % n;
        while v != (exit_i + 1) % n {
            via.push(pts[v]);
            v = (v + 1) % n;
            if via.len() > n {
                break;
            }
        }
        out.push(pts[i]);
        out.push(entry);
        out.extend(arc_between(entry, exit, &via, c, r));
        out.push(exit);
        k += len;
    }
    out
}

/// The crossing of segment `a`–`b` with the circle, nearest `a` when
/// `first`, nearest `b` otherwise. `None` when the segment misses.
fn circle_point(a: Point2, b: Point2, c: Point2, r: f64, first: bool) -> Option<Point2> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (fx, fy) = (a.x - c.x, a.y - c.y);
    let aa = dx * dx + dy * dy;
    if aa < 1e-18 {
        return None;
    }
    let bb = 2.0 * (fx * dx + fy * dy);
    let cc = fx * fx + fy * fy - r * r;
    let disc = bb * bb - 4.0 * aa * cc;
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    // A vertex already on the circle puts one root a rounding error
    // outside [0, 1] (#7027). Dropping it makes both ends the other
    // vertex, the arc collapses, and the chord stays inside the hole.
    let mut best: Option<f64> = None;
    for t in [(-bb - root) / (2.0 * aa), (-bb + root) / (2.0 * aa)] {
        if !(-1e-8..=1.0 + 1e-8).contains(&t) {
            continue;
        }
        let t = t.clamp(0.0, 1.0);
        best = Some(match best {
            Some(u) if first => u.min(t),
            Some(u) => u.max(t),
            None => t,
        });
    }
    best.map(|t| Point2::new(a.x + dx * t, a.y + dy * t))
}

/// Points of the declared circle strictly between `entry` and `exit`.
/// The sweep is the one that passes the dipped vertices; a bare chord
/// takes the short arc, which is the sag it replaces.
fn arc_between(entry: Point2, exit: Point2, via: &[Point2], c: Point2, r: f64) -> Vec<Point2> {
    let a0 = (entry.y - c.y).atan2(entry.x - c.x);
    let a1 = (exit.y - c.y).atan2(exit.x - c.x);
    let ccw = ccw_span(a0, a1);
    let tau = std::f64::consts::TAU;
    let use_ccw = if via.is_empty() {
        ccw <= tau - ccw
    } else {
        let hit = via.iter().filter(|p| ccw_span(a0, (p.y - c.y).atan2(p.x - c.x)) <= ccw + 1e-6).count();
        hit * 2 >= via.len()
    };
    let sweep = if use_ccw { ccw } else { ccw - tau };
    if sweep.abs() < 1e-8 {
        return Vec::new();
    }
    let step = {
        let x = (DIP_SAG / r).clamp(1e-8, 1.0);
        2.0 * (1.0 - x).acos()
    };
    let n = (sweep.abs() / step).ceil().max(1.0) as usize;
    (1..n)
        .map(|k| {
            let th = a0 + sweep * (k as f64 / n as f64);
            Point2::new(c.x + r * th.cos(), c.y + r * th.sin())
        })
        .collect()
}

fn ccw_span(from: f64, to: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    let mut d = (to - from) % tau;
    if d < 0.0 {
        d += tau;
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hole() -> Hole {
        Hole { xy: Point2::new(0.0, 0.0), radius: 6.0, entry_z: 0.0, floor_z: -6.0, through: false, stepped: false }
    }

    fn assert_outside(l: &Loop, h: Hole) {
        let pts = l.points();
        let n = pts.len();
        for i in 0..n {
            let d = point_segment_distance(h.xy, pts[i], pts[(i + 1) % n]);
            assert!(d > h.radius - 0.003, "edge {i} comes inside the hole by {}", h.radius - d);
        }
    }

    #[test]
    fn a_dent_and_a_long_chord_lift_to_the_circle() {
        // A bite to r = 3, and a 60° chord of the declared circle with no
        // vertex inside it. Both are the coarse wall (#7027). The outside
        // corner is not part of the hole and stays.
        let dent = Loop::new(vec![
            Point2::new(10.0, -8.0),
            Point2::new(3.0, -0.4),
            Point2::new(3.0, 0.4),
            Point2::new(10.0, 8.0),
            Point2::new(10.0, 12.0),
            Point2::new(-12.0, 12.0),
            Point2::new(-12.0, -12.0),
            Point2::new(10.0, -12.0),
        ])
        .expect("a dent");
        let h = hole();
        assert_outside(&lift_dips(&dent, &[h]), h);
        let (s, t) = (std::f64::consts::FRAC_PI_3, 0.0f64);
        let chord = Loop::new(vec![
            Point2::new(6.0 * s.cos(), 6.0 * s.sin()),
            Point2::new(6.0 * t.cos(), 6.0 * t.sin()),
            Point2::new(12.0, -4.0),
            Point2::new(12.0, 8.0),
        ])
        .expect("a chord");
        assert_outside(&lift_dips(&chord, &[h]), h);
        assert!(lift_dips(&dent, &[h]).points().iter().any(|p| (p.x + 12.0).abs() < 1e-6));
    }
}
