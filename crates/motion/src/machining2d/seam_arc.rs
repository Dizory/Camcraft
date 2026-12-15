//! #7026: a closed ring whose seam lands inside an arc run. The arc fit
//! walks the ring from its seam, so the vertices between the seam and the
//! end of the arc run are a window too short to fit, and they stayed one
//! or more chords. A chord of a convex corner arc sits inside the circle
//! by its sagitta, so the cutter passed that far into the wall at the
//! corner. Here the run is read across the seam (the ring's last arc run
//! plus the first vertices), and when one circle holds the whole window
//! the first chords become one arc on that circle. Provenance: first
//! principles - the sagitta of a chord, `r - sqrt(r^2 - c^2 / 4)`, and the
//! same both-direction circle test as `arcs::arc_over`; no vendor
//! material consulted.

use std::f64::consts::PI;

use crate::geo2d::Point2;

use super::arcs::{Over, Seg, arc_over};
use super::ring::dist;

/// How near the two ends of a walk must be for it to be a closed ring, mm.
const CLOSED: f64 = 1e-9;

/// `walk` (the arc fit of `poly`, a whole closed ring from its seam) with
/// its leading chords replaced by one arc when the ring's last arc run
/// continues on the same circle through them. Any other walk comes back
/// unchanged: an open keep, a walk that does not end on an arc, a walk
/// that starts on an arc, and leading chords that no circle within `tol`
/// holds (a real corner or a facet's flat stays lines).
pub(super) fn wrap_seam(poly: &[Point2], walk: Vec<Seg>, tol: f64, air_left: Option<bool>) -> Vec<Seg> {
    let n = poly.len();
    if n < 4 || walk.len() < 2 || dist(poly[0], poly[n - 1]) > CLOSED {
        return walk;
    }
    // The fit's leading chords, one vertex each: chord k ends on poly[k].
    let lead = walk.iter().take_while(|s| matches!(s, Seg::Line(v) if v.len() == 1)).count();
    if lead == 0 || lead >= walk.len() {
        return walk;
    }
    if !matches!(walk.last(), Some(Seg::Arc { .. })) {
        return walk;
    }
    // Where the last arc piece starts on `poly`: the end of the piece before it.
    let start = match &walk[walk.len() - 2] {
        Seg::Line(v) => v.last().copied(),
        Seg::Arc { to, .. } => Some(*to),
    };
    let Some(t) = start.and_then(|q| (1..n - 1).rev().find(|&i| poly[i] == q)) else {
        return walk;
    };
    // The longest run of leading chords that one circle holds together
    // with the tail arc's vertices, in both directions (`arc_over`). The
    // window holds the tail run itself, so the fit's sense is the ring's.
    // The sweep test is defensive: the builder takes no zero sweep, and
    // one piece must stay under half a turn.
    let mut best = None;
    for j in 1..=lead {
        let window: Vec<Point2> = poly[t..n].iter().chain(&poly[1..=j]).copied().collect();
        match arc_over(&window, tol, air_left) {
            Over::Fit(c, ccw, _) if dist(poly[0], poly[j]) > 0.0 && (0.0..PI).contains(&sweep(poly[0], poly[j], c, ccw)) => {
                best = Some((j, c, ccw));
            }
            _ => break,
        }
    }
    let Some((j, center, ccw)) = best else {
        return walk;
    };
    let mut out = Vec::with_capacity(walk.len() - j + 1);
    out.push(Seg::Arc { center, ccw, to: poly[j] });
    out.extend(walk.into_iter().skip(j));
    out
}

/// The sweep from `a` to `b` about `c` in the arc's sense, radians in `[0, 2 pi)`.
fn sweep(a: Point2, b: Point2, c: Point2, ccw: bool) -> f64 {
    let (aa, ab) = ((a.y - c.y).atan2(a.x - c.x), (b.y - c.y).atan2(b.x - c.x));
    let d = if ccw { ab - aa } else { aa - ab };
    let s = d.rem_euclid(2.0 * PI);
    if s.is_finite() { s } else { 2.0 * PI }
}

#[cfg(test)]
#[path = "seam_arc_tests.rs"]
mod tests;
